-- Debts and monthly installments. A payment is an expense linked to a debt,
-- so the amount paid is always derived from transactions.

CREATE TABLE debts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id UUID NOT NULL REFERENCES workspaces (id),
    name VARCHAR(100) NOT NULL,
    total BIGINT NOT NULL,
    monthly_amount BIGINT,
    first_due_date DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT debts_total_check CHECK (total > 0),
    CONSTRAINT debts_monthly_amount_check CHECK (monthly_amount > 0),
    CONSTRAINT debts_installment_due_check
        CHECK (monthly_amount IS NULL OR first_due_date IS NOT NULL),
    CONSTRAINT debts_workspace_id_id_unique UNIQUE (workspace_id, id)
);

-- Deleting a debt keeps its payments as ordinary expenses.
ALTER TABLE transactions
    ADD COLUMN debt_id UUID,
    ADD CONSTRAINT transactions_debt_type_check
        CHECK (debt_id IS NULL OR type = 'expense'),
    ADD CONSTRAINT transactions_debt_fk
        FOREIGN KEY (workspace_id, debt_id)
        REFERENCES debts (workspace_id, id)
        ON DELETE SET NULL (debt_id);

CREATE INDEX transactions_workspace_debt_idx
    ON transactions (workspace_id, debt_id)
    WHERE debt_id IS NOT NULL;

-- Business workspaces created before this version lack an installment category.
INSERT INTO categories (workspace_id, name, type)
SELECT id, 'Cicilan', 'expense' FROM workspaces WHERE type = 'business'
ON CONFLICT DO NOTHING;
