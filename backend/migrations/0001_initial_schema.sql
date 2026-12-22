-- Flowly v1.0 initial schema. Forward-only migration.

CREATE TABLE users (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name VARCHAR(100) NOT NULL,
    email VARCHAR(255) NOT NULL,
    password_hash TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT users_email_unique UNIQUE (email)
);

CREATE TABLE workspaces (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name VARCHAR(100) NOT NULL,
    type VARCHAR(20) NOT NULL,
    currency CHAR(3) NOT NULL DEFAULT 'IDR',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT workspaces_type_check CHECK (type IN ('personal', 'business')),
    CONSTRAINT workspaces_currency_check CHECK (currency = 'IDR')
);

CREATE TABLE workspace_members (
    workspace_id UUID NOT NULL REFERENCES workspaces (id),
    user_id UUID NOT NULL REFERENCES users (id),
    role VARCHAR(20) NOT NULL,
    joined_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, user_id),
    CONSTRAINT workspace_members_role_check CHECK (role = 'owner')
);

CREATE INDEX workspace_members_user_id_idx ON workspace_members (user_id);

CREATE TABLE accounts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id UUID NOT NULL REFERENCES workspaces (id),
    name VARCHAR(100) NOT NULL,
    type VARCHAR(30) NOT NULL,
    opening_balance BIGINT NOT NULL DEFAULT 0,
    is_active BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT accounts_type_check CHECK (type IN ('cash', 'bank', 'e_wallet')),
    CONSTRAINT accounts_opening_balance_check CHECK (opening_balance >= 0),
    CONSTRAINT accounts_workspace_id_id_unique UNIQUE (workspace_id, id)
);

CREATE INDEX accounts_workspace_id_is_active_idx ON accounts (workspace_id, is_active);

CREATE TABLE categories (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id UUID NOT NULL REFERENCES workspaces (id),
    name VARCHAR(100) NOT NULL,
    type VARCHAR(20) NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT categories_type_check CHECK (type IN ('income', 'expense')),
    CONSTRAINT categories_workspace_id_id_unique UNIQUE (workspace_id, id)
);

CREATE INDEX categories_workspace_id_type_is_active_idx
    ON categories (workspace_id, type, is_active);

-- Active category names are case-insensitively unique per workspace and type.
-- Archived rows are excluded so their names can be reused.
CREATE UNIQUE INDEX categories_active_name_unique_idx
    ON categories (workspace_id, type, lower(name))
    WHERE is_active;

CREATE TABLE transactions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id UUID NOT NULL REFERENCES workspaces (id),
    type VARCHAR(20) NOT NULL,
    account_id UUID,
    category_id UUID,
    from_account_id UUID,
    to_account_id UUID,
    amount BIGINT NOT NULL,
    description TEXT,
    transaction_date DATE NOT NULL,
    created_by UUID NOT NULL REFERENCES users (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT transactions_type_check CHECK (type IN ('income', 'expense', 'transfer')),
    CONSTRAINT transactions_amount_check CHECK (amount > 0),
    CONSTRAINT transactions_type_fields_check CHECK (
        (
            type IN ('income', 'expense')
            AND account_id IS NOT NULL
            AND category_id IS NOT NULL
            AND from_account_id IS NULL
            AND to_account_id IS NULL
        )
        OR
        (
            type = 'transfer'
            AND account_id IS NULL
            AND category_id IS NULL
            AND from_account_id IS NOT NULL
            AND to_account_id IS NOT NULL
            AND from_account_id <> to_account_id
        )
    ),
    CONSTRAINT transactions_account_fk
        FOREIGN KEY (workspace_id, account_id)
        REFERENCES accounts (workspace_id, id),
    CONSTRAINT transactions_category_fk
        FOREIGN KEY (workspace_id, category_id)
        REFERENCES categories (workspace_id, id),
    CONSTRAINT transactions_from_account_fk
        FOREIGN KEY (workspace_id, from_account_id)
        REFERENCES accounts (workspace_id, id),
    CONSTRAINT transactions_to_account_fk
        FOREIGN KEY (workspace_id, to_account_id)
        REFERENCES accounts (workspace_id, id)
);

CREATE INDEX transactions_workspace_date_idx
    ON transactions (workspace_id, transaction_date DESC);

CREATE INDEX transactions_workspace_account_date_idx
    ON transactions (workspace_id, account_id, transaction_date DESC);

CREATE INDEX transactions_workspace_category_date_idx
    ON transactions (workspace_id, category_id, transaction_date DESC);

CREATE INDEX transactions_workspace_from_account_idx
    ON transactions (workspace_id, from_account_id);

CREATE INDEX transactions_workspace_to_account_idx
    ON transactions (workspace_id, to_account_id);

-- Defense-in-depth alongside service validation: income uses an income category
-- and expense uses an expense category.
CREATE FUNCTION check_transaction_category_type() RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    category_type VARCHAR(20);
BEGIN
    IF NEW.type IN ('income', 'expense') AND NEW.category_id IS NOT NULL THEN
        SELECT c.type
        INTO category_type
        FROM categories c
        WHERE c.id = NEW.category_id
          AND c.workspace_id = NEW.workspace_id;

        IF NOT FOUND THEN
            RAISE EXCEPTION 'transaction category must exist in the same workspace'
                USING ERRCODE = 'foreign_key_violation';
        END IF;

        IF category_type <> NEW.type THEN
            RAISE EXCEPTION 'transaction category type must match transaction type'
                USING ERRCODE = 'check_violation';
        END IF;
    END IF;

    RETURN NEW;
END;
$$;

CREATE TRIGGER transactions_check_category_type
BEFORE INSERT OR UPDATE OF type, category_id, workspace_id ON transactions
FOR EACH ROW EXECUTE FUNCTION check_transaction_category_type();

CREATE TABLE sessions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_seen_at TIMESTAMPTZ,
    CONSTRAINT sessions_token_hash_unique UNIQUE (token_hash)
);

CREATE INDEX sessions_user_id_expires_at_idx ON sessions (user_id, expires_at);
