# Flowly --- Product Requirements Document

**Version:** 1.0.0\
**Status:** Ready for implementation planning\
**Product type:** Personal and small-business financial management web
application\
**Primary currency:** IDR (Indonesian rupiah)\
**Backend:** Rust + Axum\
**Frontend:** Astro\
**Database:** PostgreSQL\
**Architecture:** Modular monolith, REST API, static Astro frontend\
**Audience:** Solo developer / AI coding agent

------------------------------------------------------------------------

## 0. Instructions for the AI coding agent

This document is the product and implementation contract for Flowly
v1.0.

### 0.1 Operating rules

1.  Read this document before modifying the repository.
2.  Do not start implementation until the repository structure, existing
    code, and available tooling have been inspected.
3.  Implement only the v1.0 scope described here. Do not silently add
    features from the future roadmap.
4.  Prefer simple, explicit, maintainable code over premature
    abstractions.
5.  Use a modular monolith. Do not introduce microservices, message
    brokers, Kubernetes, or unnecessary infrastructure.
6.  Keep financial calculations on the backend. The frontend may format
    and visualize values but must not be the source of truth for
    balances or reports.
7.  Enforce ownership and workspace authorization on every protected
    backend operation. Never rely on frontend route guards for security.
8.  Use database transactions for operations that modify multiple
    related records or affect account balances.
9.  Never use floating-point types for monetary values.
10. Add or update tests for every business rule and bug fix.
11. Do not claim a feature is complete unless its acceptance criteria
    and relevant tests pass.
12. If a requirement is ambiguous, document the ambiguity and choose the
    safest minimal behavior. Do not invent a major product feature.
13. Keep secrets out of source control. Provide `.env.example` with
    placeholder values only.
14. Update `README.md` and technical documentation when setup, behavior,
    or API contracts change.
15. Work in small milestones. At the end of each milestone, report
    changed files, commands run, test results, and known limitations.

### 0.2 Recommended implementation sequence

Implement in this order:

1.  Repository inspection and project skeleton.
2.  PostgreSQL schema and migrations.
3.  Configuration, application state, error model, and health endpoint.
4.  Authentication and workspace creation.
5.  Workspace authorization.
6.  Account and category APIs.
7.  Transaction domain logic and APIs.
8.  Dashboard and reporting APIs.
9.  Astro UI and API integration.
10. Security hardening, integration tests, deployment, and
    documentation.

Do not build the complete frontend before the API contracts and
financial domain logic are stable.

### 0.3 Definition of implementation-ready

Before coding, produce a short implementation plan that maps this
document to: - milestones; - modules and files; - database migrations; -
API endpoints; - tests; - environment variables; - local development and
deployment commands.

Do not ask the user to repeat requirements already defined here.

------------------------------------------------------------------------

# 1. Product overview

## 1.1 Product summary

Flowly is a web application that helps an individual manage personal
finances and small-business finances in one platform while keeping the
two financial contexts separate.

Users can record income, expenses, and transfers; manage financial
accounts and categories; view account balances; and inspect cash-flow
summaries and reports.

Flowly v1.0 is a cash-flow management tool. It is not a complete
accounting, tax, banking, or invoicing platform.

## 1.2 Problem statement

Target users may: - lack a consistent record of income and expenses; -
use multiple cash, bank, and e-wallet accounts; - mix personal and
business money; - struggle to understand where money is coming from and
where it goes; - lack reliable monthly cash-flow summaries; - rely on
spreadsheets or informal notes.

Flowly provides a single place to record and review these activities.

## 1.3 Product objectives

Flowly v1.0 must allow a user to:

1.  Register, log in, and securely access their own data.
2.  Use separate Personal and Business workspaces.
3.  Create and manage financial accounts in each workspace.
4.  Record income, expenses, and transfers.
5.  See accurate account balances.
6.  Review cash flow for a selected date range.
7.  Review income and expense breakdowns by category.
8.  Keep data isolated between workspaces and users.

## 1.4 Product principles

-   **Correctness first:** financial calculations must be deterministic
    and testable.
-   **Separation:** personal and business records must never be mixed
    accidentally.
-   **Clarity:** users should understand the difference between income,
    expense, and transfer.
-   **Security:** the backend is the authority for identity,
    authorization, and calculations.
-   **Small scope:** ship a reliable cash-flow MVP before adding ERP
    features.

------------------------------------------------------------------------

# 2. Users and use cases

## 2.1 Target users

-   Individuals tracking personal income and expenses.
-   Freelancers separating personal and work-related finances.
-   Small-business owners tracking business cash flow.
-   Solo entrepreneurs managing cash, bank, and e-wallet balances.

## 2.2 Primary user journeys

### Journey A --- Personal income and expense

1.  User logs in.
2.  User selects Personal workspace.
3.  User creates or selects a financial account.
4.  User records income.
5.  User records an expense.
6.  Dashboard reflects the updated account balance and cash flow.

### Journey B --- Business cash flow

1.  User selects Business workspace.
2.  User records revenue received from a customer or service.
3.  User records a business expense.
4.  Dashboard shows business income, expense, net cash flow, and account
    balances.

Customer records and invoice management are not part of v1.0. A
description field may be used to identify the source of a transaction.

### Journey C --- Transfer between accounts

1.  User selects a source account and destination account in the same
    workspace.
2.  User enters a positive amount and date.
3.  System records the transfer atomically.
4.  Source balance decreases and destination balance increases.
5.  Total workspace balance and income/expense totals remain unchanged.

------------------------------------------------------------------------

# 3. Scope

## 3.1 In scope --- MVP

### A. Authentication

-   User registration.
-   Login.
-   Logout.
-   Current-user endpoint.
-   Secure server-managed session.
-   Password hashing.

### B. Workspaces

-   Automatically create one Personal workspace and one Business
    workspace on registration.
-   List workspaces belonging to the current user.
-   Read workspace details.
-   Update workspace display name.
-   Switch active workspace in the frontend.
-   Enforce workspace membership in the backend.

### C. Accounts

-   Create account.
-   List accounts in a workspace.
-   Read account details and calculated balance.
-   Update account name and type.
-   Archive account.
-   Support cash, bank, and e-wallet account types.
-   Support opening balance.

### D. Categories

-   Seed default income and expense categories for each workspace.
-   List categories.
-   Create custom categories.
-   Rename categories.
-   Archive categories.
-   Keep income and expense category types distinct.

### E. Transactions

-   Create income.
-   Create expense.
-   Create transfer.
-   List transactions with pagination and filters.
-   Read transaction details.
-   Update transactions.
-   Delete transactions.
-   Validate account, category, workspace, and balance rules.

### F. Dashboard

-   Total current balance across active accounts in the selected
    workspace.
-   Income total for selected period.
-   Expense total for selected period.
-   Net cash flow for selected period.
-   Recent transactions.
-   Cash-flow time series suitable for a chart.

### G. Reports

-   Cash-flow report by date range.
-   Income breakdown by category.
-   Expense breakdown by category.
-   Transaction list for a date range.

### H. Frontend

-   Login and registration pages.
-   Workspace selector.
-   Dashboard.
-   Account management.
-   Category management.
-   Transaction list and transaction form.
-   Reports page.
-   Settings page for basic profile/workspace display information.
-   Loading, empty, validation-error, and server-error states.

## 3.2 Out of scope --- v1.0

Do not implement these unless the user explicitly changes the scope: -
Bank API integrations or automatic bank synchronization. - Payment
gateway. - Full double-entry accounting ledger. - Tax calculation or tax
filing. - Payroll. - Inventory. - Customer relationship management
(CRM). - Invoice generation and payment collection. - Accounts
receivable/payable workflows. - Multi-currency. - Multi-user business
teams and employee roles. - Cross-workspace transfers. - Mobile native
application. - AI financial advice or automated recommendations. -
Automated recurring transactions. - Budget planning. - PDF export.

------------------------------------------------------------------------

# 4. Domain model and business rules

## 4.1 Workspace model

Each registered user receives two workspaces: - `personal` - `business`

For v1.0: - A workspace has exactly one owner. - Workspace membership is
represented in the database to support future expansion. - The owner is
the only member role supported by the application. - A user can access
only workspaces for which they have a membership record. - All accounts,
categories, and transactions belong to exactly one workspace. - Personal
and Business data are not consolidated in v1.0. - Cross-workspace
transfers are prohibited.

Workspace type is immutable after creation in v1.0.

## 4.2 Money representation

-   Currency is `IDR` in v1.0.
-   Store monetary values as integer rupiah using PostgreSQL `BIGINT`
    and Rust `i64`.
-   Never use `f32`, `f64`, or floating-point database types for money.
-   API monetary values are JSON integers.
-   Amounts for income, expense, and transfer must be strictly greater
    than zero.
-   Reject values that exceed the supported `BIGINT` range.
-   Display formatting is a frontend concern; stored values remain
    integer rupiah.

## 4.3 Account model

Supported account types: - `cash` - `bank` - `e_wallet`

Account fields: - ID - workspace ID - name - type - opening balance -
active/archive state - timestamps

Opening balance may be zero or positive. Negative opening balances are
not supported in v1.0.

An account with transaction history must be archived rather than
permanently deleted. Archived accounts: - remain visible in historical
transactions; - are excluded from new transaction creation; - are
excluded from the default current-account list; - remain included in
historical calculations for the period in which they held funds.

## 4.4 Transaction types

Supported types: - `income` - `expense` - `transfer`

### Income

Required: - workspace; - destination account (`account_id`); - income
category (`category_id`); - positive amount; - transaction date.

Effect: - increases the selected account balance; - contributes to
income total and positive cash flow.

### Expense

Required: - workspace; - source account (`account_id`); - expense
category (`category_id`); - positive amount; - transaction date.

Effect: - decreases the selected account balance; - contributes to
expense total and negative cash flow.

### Transfer

Required: - workspace; - source account (`from_account_id`); -
destination account (`to_account_id`); - positive amount; - transaction
date.

Rules: - source and destination must be different; - both accounts must
belong to the same workspace; - both accounts must be active when the
transfer is created; - transfer does not use a category; - source
account balance must be sufficient; - transfer is atomic; - transfer
does not contribute to income, expense, or net cash flow.

## 4.5 Balance formula

For an account:

`balance = opening_balance + income - expense + transfer_in - transfer_out`

For a workspace:

`total_balance = sum(balance of all workspace accounts)`

The workspace total must include archived accounts when they have
historical balances. The dashboard may show active and archived account
balances separately, but must not silently omit money held in an
archived account from the workspace total.

## 4.6 Cash-flow formula

For a selected date range:

`net_cash_flow = total_income - total_expense`

Transfers are excluded from both income and expense.

Cash flow is calculated using `transaction_date`, not record creation
time.

Cash flow is not the same as accounting profit. The UI and documentation
must not label net cash flow as net profit.

## 4.7 Insufficient balance policy

-   Expense creation must be rejected if it would make the source
    account balance negative.
-   Transfer creation must be rejected if it would make the source
    account balance negative.
-   Income increases balance.
-   Updates must validate the resulting balance after accounting for the
    old transaction being replaced.
-   Deletion of an income or transfer-in must be rejected if reversing
    it would make the affected account balance negative.
-   The application must not leave partial writes after a rejected
    operation.

### Concurrency requirement

Two concurrent expense/transfer requests must not both spend the same
available balance.

Use a database transaction and an appropriate locking or serialization
strategy. A recommended approach is to lock the affected account rows in
a stable order with `SELECT ... FOR UPDATE`, then calculate the
resulting balance and write the transaction before committing.

For an update or delete, lock every affected account in a stable
deterministic order to reduce deadlock risk.

## 4.8 Transaction update rules

When updating a transaction: 1. Load the existing transaction within the
authorized workspace. 2. Lock all old and new affected account rows in
deterministic order. 3. Compute balances as if the old transaction were
reversed. 4. Validate the proposed new transaction. 5. Apply the update
atomically. 6. Commit only if every validation succeeds.

Changing a transaction's workspace is prohibited.

Changing an income to expense, expense to income, or transaction to
transfer is permitted only if the request provides all fields required
by the new type and all balance rules pass.

## 4.9 Delete and historical integrity

For v1.0, transactions may be hard-deleted by the owner. Every deletion
must: - be scoped to the authorized workspace; - validate the balance
impact; - execute atomically; - update dashboard and report results
through recalculation.

Audit logs and soft deletion are deferred. Do not claim the system
provides immutable accounting records.

## 4.10 Category rules

Category types: - `income` - `expense`

Rules: - Income requires an income category. - Expense requires an
expense category. - Transfer has no category. - Category must belong to
the same workspace as the transaction. - Archived categories cannot be
selected for new transactions. - Existing historical transactions retain
their category reference when a category is archived. - A category
referenced by transactions cannot be hard-deleted; archive it instead.

## 4.11 Date and time rules

-   Transaction dates use PostgreSQL `DATE` and ISO 8601 `YYYY-MM-DD` in
    the API.
-   Creation and update timestamps use `TIMESTAMPTZ`.
-   Store timestamps in UTC.
-   Date-range filters are inclusive at both ends.
-   Reject invalid dates and `start_date > end_date`.
-   The v1.0 interface may display dates in the user's local timezone,
    but transaction date is a calendar date and must not shift due to
    timezone conversion.

## 4.12 Dashboard period defaults

-   Default dashboard period: current calendar month.
-   The API must accept explicit `start_date` and `end_date`.
-   Current balance is an as-of-now value, not a period-only value.
-   Income, expense, and net cash flow are limited to the selected
    period.
-   Recent transactions are ordered by transaction date descending, then
    creation timestamp descending.

------------------------------------------------------------------------

# 5. Database design

Use PostgreSQL with UUID primary keys. Use migrations checked into
source control.

## 5.1 Tables

### `users`

  Column            Type           Rules
  ----------------- -------------- ----------------------------------------
  `id`              UUID           Primary key
  `name`            VARCHAR(100)   Not null
  `email`           VARCHAR(255)   Not null, unique, normalized lowercase
  `password_hash`   TEXT           Not null
  `created_at`      TIMESTAMPTZ    Not null, default now
  `updated_at`      TIMESTAMPTZ    Not null, default now

### `workspaces`

  Column         Type           Rules
  -------------- -------------- --------------------------
  `id`           UUID           Primary key
  `name`         VARCHAR(100)   Not null
  `type`         VARCHAR(20)    `personal` or `business`
  `currency`     CHAR(3)        `IDR` for v1.0
  `created_at`   TIMESTAMPTZ    Not null
  `updated_at`   TIMESTAMPTZ    Not null

Add a check constraint for workspace type and currency.

### `workspace_members`

  Column           Type          Rules
  ---------------- ------------- ------------------
  `workspace_id`   UUID          FK to workspaces
  `user_id`        UUID          FK to users
  `role`           VARCHAR(20)   `owner` for v1.0
  `joined_at`      TIMESTAMPTZ   Not null

Primary key: (`workspace_id`, `user_id`).

Add indexes for lookups by `user_id`.

### `accounts`

  Column              Type           Rules
  ------------------- -------------- ----------------------------
  `id`                UUID           Primary key
  `workspace_id`      UUID           Not null
  `name`              VARCHAR(100)   Not null
  `type`              VARCHAR(30)    `cash`, `bank`, `e_wallet`
  `opening_balance`   BIGINT         Not null, default 0, \>= 0
  `is_active`         BOOLEAN        Not null, default true
  `created_at`        TIMESTAMPTZ    Not null
  `updated_at`        TIMESTAMPTZ    Not null

Use a composite unique key (`workspace_id`, `id`) to support
workspace-safe foreign keys.

### `categories`

  Column           Type           Rules
  ---------------- -------------- ------------------------
  `id`             UUID           Primary key
  `workspace_id`   UUID           Not null
  `name`           VARCHAR(100)   Not null
  `type`           VARCHAR(20)    `income` or `expense`
  `is_active`      BOOLEAN        Not null, default true
  `created_at`     TIMESTAMPTZ    Not null
  `updated_at`     TIMESTAMPTZ    Not null

Use a composite unique key (`workspace_id`, `id`). Consider a unique
case-insensitive category name per workspace and type.

### `transactions`

Use one row per financial event. Transfer is represented in the same
table with source and destination account references.

  Column               Type          Rules
  -------------------- ------------- ---------------------------------
  `id`                 UUID          Primary key
  `workspace_id`       UUID          Not null
  `type`               VARCHAR(20)   `income`, `expense`, `transfer`
  `account_id`         UUID          Nullable; income/expense only
  `category_id`        UUID          Nullable; income/expense only
  `from_account_id`    UUID          Nullable; transfer only
  `to_account_id`      UUID          Nullable; transfer only
  `amount`             BIGINT        Not null, \> 0
  `description`        TEXT          Nullable
  `transaction_date`   DATE          Not null
  `created_by`         UUID          FK to users
  `created_at`         TIMESTAMPTZ   Not null
  `updated_at`         TIMESTAMPTZ   Not null

Use composite foreign keys to ensure referenced accounts and categories
belong to the same workspace: - (`workspace_id`, `account_id`)
references accounts (`workspace_id`, `id`); - (`workspace_id`,
`category_id`) references categories (`workspace_id`, `id`); -
(`workspace_id`, `from_account_id`) references accounts (`workspace_id`,
`id`); - (`workspace_id`, `to_account_id`) references accounts
(`workspace_id`, `id`).

Add CHECK constraints: - `amount > 0`; - income: `account_id` and
`category_id` non-null; transfer fields null; - expense: `account_id`
and `category_id` non-null; transfer fields null; - transfer:
`from_account_id` and `to_account_id` non-null; `account_id` and
`category_id` null; source differs from destination.

Also enforce category type matching transaction type in service logic
and, if practical, with a database trigger or a normalized schema
constraint. Do not rely on a frontend check.

### `sessions`

Recommended server-side session table:

  Column           Type          Rules
  ---------------- ------------- -----------------------
  `id`             UUID          Primary key
  `user_id`        UUID          FK to users
  `token_hash`     TEXT          Unique, not raw token
  `expires_at`     TIMESTAMPTZ   Not null
  `created_at`     TIMESTAMPTZ   Not null
  `last_seen_at`   TIMESTAMPTZ   Nullable

Store only a cryptographic hash of the session token in the database.
Generate a cryptographically secure random token and send the raw token
only in the cookie.

## 5.2 Relationships

-   One user can belong to multiple workspaces in the schema, but v1.0
    creates exactly two workspaces per user.
-   One workspace has many accounts.
-   One workspace has many categories.
-   One workspace has many transactions.
-   An account can be referenced by many income/expense transactions.
-   An account can be the source or destination of many transfers.
-   A category can classify many transactions.
-   A user can have multiple sessions.

## 5.3 Seed data

On registration, create: - one Personal workspace; - one Business
workspace; - owner membership for both; - default categories for each
workspace.

Suggested Personal categories:

Income: - Salary - Freelance - Business - Gift - Other

Expense: - Food - Transportation - Shopping - Bills - Health -
Education - Entertainment - Other

Suggested Business categories:

Income: - Sales - Services - Other

Expense: - Operations - Marketing - Hosting - Equipment -
Transportation - Other

Do not automatically create accounts unless the product owner explicitly
approves a default account. If creating a default account is chosen,
document it and use a zero opening balance.

## 5.4 Indexes

At minimum: - `users(email)` unique; - `workspace_members(user_id)`; -
`accounts(workspace_id, is_active)`; -
`categories(workspace_id, type, is_active)`; -
`transactions(workspace_id, transaction_date DESC)`; -
`transactions(workspace_id, account_id, transaction_date DESC)`; -
`transactions(workspace_id, category_id, transaction_date DESC)`; -
`transactions(workspace_id, from_account_id)`; -
`transactions(workspace_id, to_account_id)`; - `sessions(token_hash)`
unique; - `sessions(user_id, expires_at)`.

Review indexes against actual query patterns; avoid adding redundant
indexes.

## 5.5 Balance computation strategy

For v1.0, derive balances from opening balance and transaction history.
Do not introduce a mutable cached balance column unless performance
measurements justify it.

A balance query must account for: - income into the account; - expenses
from the account; - transfers into the account; - transfers out of the
account.

Use SQL aggregation or a well-tested repository query. Ensure the same
calculation is used consistently by account detail and dashboard
endpoints.

------------------------------------------------------------------------

# 6. API specification

## 6.1 Conventions

Base path: `/api/v1`

-   Content type: `application/json`.
-   Authentication: server-side session cookie.
-   IDs: UUID strings.
-   Dates: `YYYY-MM-DD`.
-   Monetary values: integer IDR.
-   Pagination: page-based, default page 1 and limit 20, maximum limit
    100.
-   All protected endpoints require authentication.
-   All workspace-scoped endpoints require membership in the specified
    workspace.
-   Use consistent error response shape.

### Success response

``` json
{
  "success": true,
  "data": {},
  "message": "Optional human-readable message"
}
```

### Error response

``` json
{
  "success": false,
  "error": {
    "code": "VALIDATION_ERROR",
    "message": "The request is invalid",
    "details": {}
  }
}
```

`details` may be omitted when there are no field-level errors. Never
return stack traces, SQL details, secrets, or internal implementation
data.

## 6.2 HTTP status conventions

  Status   Meaning
  -------- ------------------------------------------------
  200      Successful read or update
  201      Resource created
  204      Successful delete/logout with no response body
  400      Malformed request
  401      Missing or invalid authentication
  403      Authenticated but not authorized
  404      Resource not found within authorized scope
  409      Conflict, such as duplicate email
  422      Valid JSON but business-rule validation failed
  500      Unexpected server error

For resources outside the user's authorized scope, returning 404 instead
of 403 is acceptable to reduce resource enumeration. Apply this
consistently.

## 6.3 Authentication endpoints

### `POST /auth/register`

Request:

``` json
{
  "name": "Example User",
  "email": "user@example.com",
  "password": "a-strong-password"
}
```

Behavior: - validate name, email, and password; - normalize email to
lowercase and trim whitespace; - hash password using Argon2id; - create
user, two workspaces, memberships, and default categories atomically; -
create a session and set the session cookie.

Response: `201 Created` with safe user and workspace summaries. Never
return password hash or raw session token in JSON.

### `POST /auth/login`

Request:

``` json
{
  "email": "user@example.com",
  "password": "a-strong-password"
}
```

Behavior: - normalize email; - verify password hash; - create a new
server-side session; - set secure session cookie; - return current user
summary.

Invalid credentials return a generic authentication error.

### `POST /auth/logout`

Behavior: - revoke current session; - clear session cookie; - return
`204 No Content`.

### `GET /auth/me`

Returns current authenticated user and their workspace summaries.

## 6.4 Workspace endpoints

### `GET /workspaces`

Returns workspaces where the authenticated user is a member.

### `GET /workspaces/{workspace_id}`

Returns workspace details after membership validation.

### `PATCH /workspaces/{workspace_id}`

Request:

``` json
{
  "name": "My Business"
}
```

Only the workspace owner can update the name. Workspace type and
currency are immutable in v1.0.

## 6.5 Account endpoints

### `GET /workspaces/{workspace_id}/accounts`

Query parameters: - `include_archived` (optional boolean, default
false).

Returns account summaries and calculated balances.

### `POST /workspaces/{workspace_id}/accounts`

Request:

``` json
{
  "name": "Main Bank",
  "type": "bank",
  "opening_balance": 1000000
}
```

### `GET /accounts/{account_id}`

Returns account details and calculated current balance. Resolve
workspace ownership before returning data.

### `PATCH /accounts/{account_id}`

Request:

``` json
{
  "name": "Updated Account Name",
  "type": "e_wallet"
}
```

Do not allow changing opening balance through this endpoint after the
account has transactions. If editing opening balance is later required,
define a separate audited adjustment workflow.

### `DELETE /accounts/{account_id}`

Archive the account. Do not physically delete an account with
transaction history.

Reject archiving if it would make active workflows impossible only when
necessary; historical data must remain accessible.

## 6.6 Category endpoints

### `GET /workspaces/{workspace_id}/categories`

Query parameters: - `type=income|expense` (optional); -
`include_archived` (optional, default false).

### `POST /workspaces/{workspace_id}/categories`

Request:

``` json
{
  "name": "Freelance",
  "type": "income"
}
```

### `PATCH /categories/{category_id}`

Request:

``` json
{
  "name": "Consulting"
}
```

Do not permit changing category type in v1.0 because existing
transactions may depend on it.

### `DELETE /categories/{category_id}`

Archive category. Preserve historical transaction references.

## 6.7 Transaction endpoints

### `GET /workspaces/{workspace_id}/transactions`

Query parameters: - `type=income|expense|transfer` (optional); -
`account_id` (optional); - `category_id` (optional); - `start_date`
(optional); - `end_date` (optional); - `page` (default 1); - `limit`
(default 20, maximum 100); - `sort=transaction_date_desc` (default).

Validate date range and ensure filters refer to resources in the same
workspace.

### `POST /workspaces/{workspace_id}/transactions`

Income request:

``` json
{
  "type": "income",
  "account_id": "UUID",
  "category_id": "UUID",
  "amount": 1500000,
  "description": "Website project payment",
  "transaction_date": "2026-12-22"
}
```

Expense request:

``` json
{
  "type": "expense",
  "account_id": "UUID",
  "category_id": "UUID",
  "amount": 150000,
  "description": "Hosting expense",
  "transaction_date": "2026-12-22"
}
```

Transfer request:

``` json
{
  "type": "transfer",
  "from_account_id": "UUID",
  "to_account_id": "UUID",
  "amount": 500000,
  "description": "Move funds to e-wallet",
  "transaction_date": "2026-12-22"
}
```

The backend must validate the type-specific fields, workspace
membership, account state, category type, positive amount, and
sufficient balance. Perform all checks and writes within an appropriate
database transaction.

### `GET /transactions/{transaction_id}`

Returns transaction details only if the authenticated user is a member
of its workspace.

### `PATCH /transactions/{transaction_id}`

Accept the same type-specific fields as create, excluding workspace ID.
The transaction's workspace cannot change.

The update operation must reverse the old transaction's balance effect
for validation, validate the new transaction, and persist atomically.

### `DELETE /transactions/{transaction_id}`

Delete transaction after validating the reversal does not create a
negative account balance. Return `204 No Content`.

## 6.8 Dashboard endpoint

### `GET /workspaces/{workspace_id}/dashboard`

Query parameters: - `start_date` (optional; default first day of current
month); - `end_date` (optional; default current date).

Example response:

``` json
{
  "success": true,
  "data": {
    "currency": "IDR",
    "total_balance": 2500000,
    "period": {
      "start_date": "2026-12-01",
      "end_date": "2026-12-22"
    },
    "total_income": 3500000,
    "total_expense": 1000000,
    "net_cash_flow": 2500000,
    "recent_transactions": [],
    "cash_flow_series": []
  }
}
```

`total_balance` is the current total across all accounts in the
workspace, including archived accounts with historical balances. Period
totals use the selected date range.

## 6.9 Report endpoints

### `GET /workspaces/{workspace_id}/reports/cash-flow`

Required query parameters: - `start_date`; - `end_date`; - optional
`group_by=day|month`.

Returns income, expense, and net cash flow per bucket. For v1.0,
validate that the date range is not excessive; document a reasonable
maximum range if needed.

### `GET /workspaces/{workspace_id}/reports/income`

Required date range. Returns income totals grouped by category.

### `GET /workspaces/{workspace_id}/reports/expenses`

Required date range. Returns expense totals grouped by category.

Transfers must not appear in any income or expense breakdown.

------------------------------------------------------------------------

# 7. Frontend requirements

## 7.1 Technology

-   Astro for page rendering and component structure.
-   Use lightweight browser-side JavaScript for interactive forms and
    API calls.
-   Do not add React or another UI framework unless a concrete
    requirement justifies it.
-   Use a chart library such as Chart.js only for chart rendering.
-   Keep frontend calculations limited to formatting and presentation.
-   The backend API is the authority for balances and financial
    summaries.

## 7.2 Required pages

  -----------------------------------------------------------------------
  Page                    Route                   Purpose
  ----------------------- ----------------------- -----------------------
  Login                   `/login`                User authentication

  Register                `/register`             Account creation

  Dashboard               `/`                     Financial overview

  Transactions            `/transactions`         Transaction list and
                                                  filters

  New transaction         `/transactions/new`     Create income, expense,
                                                  or transfer

  Accounts                `/accounts`             Manage accounts

  Categories              `/categories`           Manage categories

  Reports                 `/reports`              Cash-flow and category
                                                  reports

  Settings                `/settings`             Basic profile and
                                                  workspace settings
  -----------------------------------------------------------------------

## 7.3 Navigation

Main navigation: - Dashboard - Transactions - Accounts - Categories -
Reports - Settings

A visible workspace selector must allow switching between Personal and
Business. Switching workspace must reload all workspace-scoped data and
must not reuse stale data from the previous workspace.

## 7.4 UI states

Every data-driven page must handle: - loading; - successful data; -
empty state; - validation errors; - unauthorized session; -
forbidden/not-found response; - server/network failure.

Forms must disable duplicate submission while a request is pending and
display field-level validation errors where practical.

## 7.5 Security requirements in frontend

-   Do not store session tokens in `localStorage` or `sessionStorage`.
-   Use same-origin API requests where possible.
-   Use `credentials: "include"` for cookie-based sessions when
    required.
-   Do not treat hiding a page or button as authorization.
-   Do not include secrets in frontend environment variables.
-   Protect state-changing requests with the backend's CSRF strategy.

------------------------------------------------------------------------

# 8. Backend architecture requirements

## 8.1 Architecture style

Use a modular monolith. One Axum application serves the REST API and, in
production, may serve the built Astro static files.

Development: - Astro dev server serves the frontend. - Axum serves
`/api/v1/*`. - Configure the Astro/Vite development proxy so `/api`
forwards to Axum. - Avoid unnecessary CORS configuration when using the
proxy.

Production: - Build Astro to static output. - Axum serves `/api/v1/*`. -
Axum serves static files from Astro's `dist/` directory. - Configure
SPA/static fallback carefully so unknown API paths do not return the
frontend HTML. - Do not enable Astro SSR in v1.0.

## 8.2 Backend module responsibilities

Recommended modules:

-   `config`: environment configuration.
-   `state`: shared application state, database pool.
-   `routes`: route registration.
-   `handlers`: HTTP extraction and response mapping.
-   `services`: business rules and orchestration.
-   `repositories`: SQL queries.
-   `models`: domain and database types.
-   `middleware`: session authentication and request protections.
-   `errors`: application error types and HTTP mapping.

Keep handlers thin. Financial calculations belong in service/repository
code with tests.

## 8.3 Recommended Rust dependencies

Choose compatible current stable versions when implementation begins. Do
not pin outdated versions without reason.

Likely dependencies: - `axum` - `tokio` - `serde` - `serde_json` -
`sqlx` with PostgreSQL, Tokio runtime, UUID, chrono, and migrations
support - `uuid` - `chrono` - `argon2` - `rand` or an appropriate
cryptographic randomness crate - `tower` - `tower-http` - `tracing` -
`tracing-subscriber` - `thiserror` - `dotenvy` for local development if
desired

Avoid adding dependencies that are not needed by an implemented
requirement.

## 8.4 Configuration

Provide `.env.example` with placeholders for at least:

``` dotenv
APP_ENV=development
APP_HOST=127.0.0.1
APP_PORT=8080
DATABASE_URL=postgres://flowly:change-me@localhost:5432/flowly
SESSION_COOKIE_NAME=flowly_session
SESSION_TTL_HOURS=168
SESSION_COOKIE_SECURE=false
FRONTEND_DIST_PATH=../frontend/dist
```

Production must use secure cookies and HTTPS. Validate required
configuration at startup and fail with a clear, non-secret error if
invalid.

------------------------------------------------------------------------

# 9. Security and privacy

Minimum requirements: 1. Hash passwords with Argon2id. 2. Generate
session tokens using a cryptographically secure random generator. 3.
Store only session token hashes in PostgreSQL. 4. Set `HttpOnly`,
`Secure` in production, and an appropriate `SameSite` cookie policy. 5.
Revoke session on logout. 6. Enforce session expiration. 7. Validate
workspace membership on every protected workspace/resource operation. 8.
Scope all database reads and writes to authorized workspace IDs. 9. Use
parameterized SQL through SQLx. 10. Validate all request data on the
backend. 11. Protect cookie-authenticated state-changing requests
against CSRF. 12. Apply sensible request body size limits. 13. Avoid
logging passwords, cookies, session tokens, or sensitive financial
payloads. 14. Return generic login errors. 15. Use HTTPS in production.
16. Keep database credentials and secrets outside source control.

The application is a personal finance utility, not a regulated banking
service. Do not claim bank-grade certification or compliance that has
not been independently established.

------------------------------------------------------------------------

# 10. Testing strategy

## 10.1 Unit tests

Test pure domain logic: - balance calculation; - cash-flow
calculation; - transaction type validation; - category type matching; -
transfer source/destination validation; - date-range validation; -
amount validation.

## 10.2 Integration tests

Use a real PostgreSQL test database or an isolated test database.

Test: - registration creates user, two workspaces, memberships, and
categories atomically; - duplicate email is rejected; - login and
logout; - expired/revoked sessions are rejected; - workspace access
isolation; - account CRUD/archive; - category CRUD/archive; - income
creation; - expense creation; - transfer creation; - invalid category
type; - insufficient balance; - transaction update; - transaction
deletion; - dashboard totals; - report date filtering; - cross-workspace
resource IDs are rejected; - concurrent expenses/transfers do not cause
negative balances.

## 10.3 Required financial test cases

### Case A --- Income

-   Opening balance: `500000`
-   Income: `200000`
-   Expected account balance: `700000`

### Case B --- Expense

-   Opening balance: `500000`
-   Expense: `100000`
-   Expected account balance: `400000`

### Case C --- Transfer

-   Account A opening balance: `500000`
-   Account B opening balance: `100000`
-   Transfer A to B: `200000`
-   Expected A: `300000`
-   Expected B: `300000`
-   Expected workspace total: `600000`
-   Expected income impact: `0`
-   Expected expense impact: `0`

### Case D --- Insufficient balance

-   Account balance: `100000`
-   Attempted expense: `150000`
-   Expected: request rejected; no transaction inserted; balance
    unchanged.

### Case E --- Workspace isolation

-   A user has Personal and Business workspaces.
-   Personal transactions must not appear in Business responses.
-   A different user must not read or mutate either workspace.
-   Guessing a UUID must not bypass authorization.

### Case F --- Update transaction

-   Create income of `200000`.
-   Update it to `250000`.
-   Expected balance effect is `250000`, not `450000`.

### Case G --- Delete transaction

-   Create expense of `100000`.
-   Delete it.
-   Expected account balance increases by `100000` relative to the state
    with the expense.

### Case H --- Concurrent spending

-   Account balance: `100000`.
-   Submit two concurrent expenses of `80000`.
-   At most one request may succeed.
-   Final balance must never be negative.

## 10.4 Frontend tests

At minimum, verify: - login and registration form validation; -
workspace switching; - transaction form changes fields by transaction
type; - loading and empty states; - API error display; - transaction
filters; - dashboard rendering with API-provided totals.

------------------------------------------------------------------------

# 11. Acceptance criteria

The MVP is accepted only when all required criteria below pass.

  -----------------------------------------------------------------------
  ID                      Requirement             Acceptance condition
  ----------------------- ----------------------- -----------------------
  AC-01                   Registration            A user can register
                                                  with valid details

  AC-02                   Duplicate email         Existing email cannot
                                                  register again

  AC-03                   Login                   Valid credentials
                                                  create a session

  AC-04                   Logout                  Logout revokes the
                                                  current session

  AC-05                   Session                 Expired or revoked
                                                  sessions cannot access
                                                  protected routes

  AC-06                   Workspaces              Registration creates
                                                  Personal and Business
                                                  workspaces

  AC-07                   Workspace isolation     Personal and Business
                                                  records remain separate

  AC-08                   Account creation        User can create cash,
                                                  bank, and e-wallet
                                                  accounts

  AC-09                   Account balance         Balance matches opening
                                                  balance and transaction
                                                  history

  AC-10                   Category management     User can create and
                                                  archive categories

  AC-11                   Income                  Income increases the
                                                  correct account balance

  AC-12                   Expense                 Expense decreases the
                                                  correct account balance

  AC-13                   Transfer                Transfer changes two
                                                  account balances but
                                                  not workspace total

  AC-14                   Validation              Invalid amounts,
                                                  accounts, categories,
                                                  and dates are rejected

  AC-15                   Insufficient balance    Expense/transfer cannot
                                                  make account balance
                                                  negative

  AC-16                   Update                  Updating a transaction
                                                  applies only the new
                                                  financial effect

  AC-17                   Delete                  Deleting a transaction
                                                  reverses its financial
                                                  effect safely

  AC-18                   Dashboard               Dashboard totals match
                                                  database-derived
                                                  calculations

  AC-19                   Reports                 Reports honor inclusive
                                                  date filters

  AC-20                   Authorization           Users cannot access
                                                  another user's
                                                  workspace or resources

  AC-21                   Persistence             Data remains after
                                                  application restart

  AC-22                   Concurrency             Concurrent spending
                                                  cannot overspend an
                                                  account

  AC-23                   Frontend                Required pages have
                                                  loading, empty, and
                                                  error states

  AC-24                   Documentation           Setup, environment,
                                                  migrations, tests, and
                                                  API behavior are
                                                  documented
  -----------------------------------------------------------------------

------------------------------------------------------------------------

# 12. Milestones and implementation plan

Estimates assume one developer with intermediate knowledge of Rust, SQL,
and frontend development. Estimates are indicative, not deadlines.

  Milestone   Deliverable                                         Estimate
  ----------- ----------------------------------------------- ------------
  M0          Repository inspection and implementation plan     0.5--1 day
  M1          Project skeleton, config, health endpoint          1--2 days
  M2          PostgreSQL schema and migrations                      2 days
  M3          Registration, login, sessions, workspaces          3--4 days
  M4          Workspace authorization, accounts, categories      2--3 days
  M5          Transaction domain logic and APIs                  4--5 days
  M6          Dashboard and reports APIs                         2--3 days
  M7          Astro pages and API integration                    4--6 days
  M8          Security review and integration testing            3--4 days
  M9          Deployment and documentation                       1--2 days

## 12.1 Milestone exit gates

### M0 --- Planning

-   Repository inspected.
-   Implementation plan written.
-   Toolchain and local prerequisites documented.

### M1 --- Skeleton

-   Backend starts.
-   Frontend starts.
-   Health endpoint works.
-   Environment configuration is validated.
-   Development API proxy works.

### M2 --- Database

-   Migrations apply cleanly to an empty database.
-   Constraints and indexes exist.
-   Migration rollback strategy is documented where practical.

### M3 --- Authentication and workspace

-   Registration creates the required records atomically.
-   Login/logout work.
-   Session cookie is secure under the configured environment.
-   Workspace ownership is enforced.

### M4 --- Accounts and categories

-   CRUD/archive behavior works.
-   Cross-workspace references are rejected.
-   Account balance query is tested.

### M5 --- Transactions

-   Income, expense, and transfer work.
-   Update and delete behavior is correct.
-   Insufficient-balance and concurrency tests pass.

### M6 --- Dashboard and reports

-   API totals match known test fixtures.
-   Date range behavior is tested.
-   Transfers are excluded from income/expense totals.

### M7 --- Frontend

-   Required routes exist.
-   Forms integrate with the API.
-   Workspace switching does not leak stale data.
-   Loading, empty, and error states exist.

### M8 --- Hardening

-   Authorization tests pass.
-   CSRF strategy is tested.
-   Sensitive values are not logged.
-   Full test suite passes.

### M9 --- Release

-   Production build works.
-   Astro static output is served correctly.
-   API fallback does not return frontend HTML for unknown API paths.
-   README includes deployment and backup notes.

------------------------------------------------------------------------

# 13. Definition of Done

A feature is done only when: - implementation matches the
requirements; - backend validation is present; - authorization is
enforced where applicable; - database migrations are included if
needed; - relevant unit and integration tests pass; - frontend
integration is complete where required; - error handling is
consistent; - documentation is updated; - no secrets or sensitive data
are committed.

The v1.0 release is done only when all acceptance criteria are met and
all critical financial test scenarios pass.

------------------------------------------------------------------------

# 14. Future roadmap --- not part of v1.0

Potential later releases:

  -----------------------------------------------------------------------
  Version                             Candidate features
  ----------------------------------- -----------------------------------
  v1.1                                Budget management and recurring
                                      transactions

  v1.2                                CSV/PDF export and advanced reports

  v1.3                                Customer management and invoicing

  v1.4                                Owner contributions/withdrawals and
                                      richer business cash-flow
                                      classification

  v1.5                                Product and inventory management

  v2.0                                Multiple business members, employee
                                      roles, and expanded audit history
  -----------------------------------------------------------------------

These features must not be implemented as part of v1.0 without explicit
approval.

------------------------------------------------------------------------

# 15. Final product decisions

  Decision              v1.0 choice
  --------------------- -----------------------------------------------
  Product               Flowly
  Scope                 Personal + Business
  Architecture          Modular monolith
  Backend               Rust + Axum
  Frontend              Astro static output
  Database              PostgreSQL
  API                   REST `/api/v1`
  Authentication        Server-side sessions with secure cookies
  Currency              IDR only
  Monetary storage      Integer rupiah (`BIGINT`)
  Balance strategy      Derived from opening balance and transactions
  Workspace model       One Personal + one Business per user
  Business accounting   Cash-flow tracking, not full accounting
  Deployment            Single application/server initially
  Development model     Solo developer / AI coding agent

## Guiding principle

**Build the financial core first. Make every balance trustworthy. Expand
into business management only after the MVP is reliable.**
