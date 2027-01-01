//! Bounded process-global Java action queue with fail-closed overflow handling.
//! Once an action cannot be retained, the session is incomplete until process restart.

pub(super) struct ActionQueue<T> {
    actions: Vec<T>,
    limit: usize,
    byte_limit: usize,
    retained_bytes: usize,
    incomplete: bool,
}

impl<T> ActionQueue<T> {
    #[cfg(test)]
    pub(super) const fn new(limit: usize) -> Self { Self::new_weighted(limit, usize::MAX) }

    pub(super) const fn new_weighted(limit: usize, byte_limit: usize) -> Self {
        Self { actions: Vec::new(), limit, byte_limit, retained_bytes: 0, incomplete: false }
    }

    /// On overflow, retain the prefix but quarantine the queue. Do not accept later actions
    /// as if the missing action had never existed.
    #[cfg(test)]
    pub(super) fn push(&mut self, action: T) { self.push_weighted(action, 0); }

    /// Weight is the retained dynamic payload measured by the caller; unmeasured
    /// variants are still bounded by the action-count limit, not this byte budget.
    pub(super) fn push_weighted(&mut self, action: T, bytes: usize) {
        if self.incomplete { return; }
        let Some(next) = self.retained_bytes.checked_add(bytes) else { self.incomplete = true; return; };
        if self.actions.len() >= self.limit || next > self.byte_limit {
            self.incomplete = true;
            return;
        }
        self.actions.push(action);
        self.retained_bytes = next;
    }

    /// Mark the queue unusable after a panic while its mutex was held. Its contents may
    /// reflect only part of a mutation, so recovering the mutex is not enough to resume.
    pub(super) fn invalidate(&mut self) { self.incomplete = true; }

    /// Refuse a new screen-input dispatch while earlier actions are awaiting the host.
    pub(super) fn ensure_empty(&self) -> Result<(), &'static str> {
        if self.incomplete { return Err("Java action queue overflow or interrupted; session incomplete"); }
        if !self.actions.is_empty() { return Err("Java actions already pending"); }
        Ok(())
    }

    /// Drain only a known-complete batch. A failed drain cannot be reset within this process.
    pub(super) fn take_checked(&mut self) -> Result<Vec<T>, &'static str> {
        if self.incomplete { return Err("Java action queue overflow or interrupted; session incomplete"); }
        self.retained_bytes = 0;
        Ok(std::mem::take(&mut self.actions))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn takes_actions_in_order_and_accepts_next_batch() {
        let mut q = ActionQueue::new(2);
        q.push(1); q.push(2);
        assert_eq!(q.take_checked().unwrap(), [1, 2]);
        q.push(3); assert_eq!(q.take_checked().unwrap(), [3]);
    }
    #[test]
    fn overflow_is_permanent_and_never_returns_a_partial_batch() {
        let mut q = ActionQueue::new(2);
        q.push(1); q.push(2); q.push(3);
        assert!(q.take_checked().is_err());
        q.push(4);
        assert!(q.take_checked().is_err());
        assert_eq!(q.actions, [1, 2]);
    }
    #[test]
    fn explicit_invalidation_blocks_drain_and_later_push() {
        let mut q = ActionQueue::new(2);
        q.push(1); q.invalidate(); q.push(2);
        assert!(q.take_checked().is_err());
        assert_eq!(q.actions, [1]);
    }
    #[test]
    fn empty_preflight_refuses_pending_or_incomplete_actions_without_draining() {
        let mut q = ActionQueue::new(1);
        assert!(q.ensure_empty().is_ok());
        q.push(7); assert!(q.ensure_empty().is_err());
        assert_eq!(q.take_checked().unwrap(), [7]);
        assert!(q.ensure_empty().is_ok());
        q.invalidate(); assert!(q.ensure_empty().is_err());
    }
    #[test]
    fn weighted_budget_preserves_order_resets_after_drain_and_fails_closed() {
        let mut q = ActionQueue::new_weighted(4, 8);
        q.push_weighted(1, 3); q.push_weighted(2, 5);
        assert_eq!(q.take_checked().unwrap(), [1, 2]);
        q.push_weighted(3, 8); q.push_weighted(4, 1);
        assert!(q.take_checked().is_err()); assert_eq!(q.actions, [3]);
        assert!(q.ensure_empty().is_err());
    }
    #[test]
    fn weighted_overflow_never_wraps() {
        let mut q = ActionQueue::new_weighted(3, usize::MAX);
        q.push_weighted(1, usize::MAX); q.push_weighted(2, 1);
        assert!(q.take_checked().is_err()); assert_eq!(q.actions, [1]);
    }
    #[test]
    fn zero_capacity_fails_closed() {
        let mut q = ActionQueue::new(0);
        assert!(q.take_checked().unwrap().is_empty());
        q.push(1); assert!(q.take_checked().is_err());
    }
}
