//! Limite condiviso per le operazioni parallele del generatore.

use std::sync::OnceLock;

/// Restituisce il numero massimo di worker calcolato all'avvio del processo.
pub(crate) fn worker_budget() -> usize {
    static BUDGET: OnceLock<usize> = OnceLock::new();
    *BUDGET.get_or_init(|| {
        let available = std::thread::available_parallelism().map_or(1, usize::from);
        budget_for(available)
    })
}

const fn budget_for(available: usize) -> usize {
    if available <= 1 {
        1
    } else {
        available - available.div_ceil(5)
    }
}

#[cfg(test)]
mod tests {
    use super::budget_for;

    #[test]
    fn leaves_capacity_for_the_user_when_possible() {
        assert_eq!(budget_for(1), 1);
        assert_eq!(budget_for(2), 1);
        assert_eq!(budget_for(3), 2);
        assert_eq!(budget_for(5), 4);
        assert_eq!(budget_for(12), 9);
        assert_eq!(budget_for(usize::MAX), usize::MAX - usize::MAX.div_ceil(5));
    }
}
