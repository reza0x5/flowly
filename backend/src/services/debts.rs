use chrono::{Months, NaiveDate};
use serde::Serialize;
use uuid::Uuid;

use crate::repositories::debts::DebtRow;

/// 100 years of monthly payments; keeps due dates inside the valid range.
pub const MAX_INSTALLMENTS: i64 = 1200;

#[derive(Debug, Serialize)]
pub struct Debt {
    pub id: Uuid,
    pub name: String,
    pub total: i64,
    pub monthly_amount: Option<i64>,
    pub first_due_date: Option<NaiveDate>,
    pub paid: i64,
    pub remaining: i64,
    pub installments: i64,
    pub installments_paid: i64,
    /// What completes the current installment; `None` once fully paid.
    pub next_amount: Option<i64>,
    pub next_due_date: Option<NaiveDate>,
    /// Unpaid installments whose due date is before today.
    pub overdue_installments: i64,
}

/// Payments fill installments in order, so paying early moves the next due
/// date forward and paying partly leaves the rest due on the same date.
/// A debt without a monthly amount is a single installment.
pub fn with_schedule(row: DebtRow, today: NaiveDate) -> Debt {
    let installment = row.monthly_amount.unwrap_or(row.total);
    let installments = (row.total + installment - 1) / installment;
    let remaining = (row.total - row.paid).max(0);
    let open = remaining > 0;
    let installments_paid = if open {
        row.paid / installment
    } else {
        installments
    };
    let due = |index: i64| {
        let months = Months::new(u32::try_from(index).ok()?);
        row.first_due_date?.checked_add_months(months)
    };

    Debt {
        next_amount: open.then(|| (installment - row.paid % installment).min(remaining)),
        next_due_date: if open { due(installments_paid) } else { None },
        overdue_installments: (installments_paid..installments)
            .take_while(|index| due(*index).is_some_and(|date| date < today))
            .count() as i64,
        id: row.id,
        name: row.name,
        total: row.total,
        monthly_amount: row.monthly_amount,
        first_due_date: row.first_due_date,
        paid: row.paid,
        remaining,
        installments,
        installments_paid,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn debt(monthly: Option<i64>, paid: i64, today: NaiveDate) -> Debt {
        let row = DebtRow {
            id: Uuid::nil(),
            name: "Motor".to_string(),
            total: 1000,
            monthly_amount: monthly,
            first_due_date: Some(day(2027, 1, 31)),
            paid,
        };
        with_schedule(row, today)
    }

    #[test]
    fn due_dates_follow_payments_and_month_ends() {
        let next = |paid| {
            let d = debt(Some(300), paid, day(2027, 1, 1));
            (d.installments_paid, d.next_amount, d.next_due_date)
        };
        assert_eq!(next(0), (0, Some(300), Some(day(2027, 1, 31))));
        assert_eq!(next(300), (1, Some(300), Some(day(2027, 2, 28))));
        assert_eq!(next(400), (1, Some(200), Some(day(2027, 2, 28))));
        assert_eq!(next(600), (2, Some(300), Some(day(2027, 3, 31))));
        assert_eq!(next(900), (3, Some(100), Some(day(2027, 4, 30))));
        assert_eq!(next(1000), (4, None, None));
        assert_eq!(next(1500), (4, None, None));
    }

    #[test]
    fn overdue_counts_only_missed_installments() {
        let overdue = |monthly, paid, today| debt(monthly, paid, today).overdue_installments;
        assert_eq!(overdue(Some(300), 0, day(2027, 1, 31)), 0);
        assert_eq!(overdue(Some(300), 0, day(2027, 2, 1)), 1);
        assert_eq!(overdue(Some(300), 300, day(2027, 3, 1)), 1);
        assert_eq!(overdue(Some(300), 600, day(2027, 3, 1)), 0);
        assert_eq!(overdue(Some(300), 0, day(2030, 1, 1)), 4);
        assert_eq!(overdue(Some(300), 1000, day(2030, 1, 1)), 0);
        assert_eq!(overdue(None, 999, day(2027, 2, 1)), 1);
    }
}
