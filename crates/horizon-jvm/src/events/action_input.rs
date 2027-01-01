//! Validation of native action inputs before they enter the ordered queue.
//! A failed Java string read must never be confused with an intentionally empty slot.

pub(crate) fn optional_string<E>(is_null: bool, read: impl FnOnce() -> Result<String,E>) -> Result<Option<String>, &'static str> {
    if is_null { Ok(None) } else { read().map(Some).map_err(|_| "failed to read Java string") }
}

pub(crate) fn slot_item<E>(slot: i32, item_is_null: bool, read: impl FnOnce() -> Result<String,E>) -> Result<(usize, Option<String>), &'static str> {
    let slot=usize::try_from(slot).map_err(|_| "negative Java inventory slot")?;
    optional_string(item_is_null, read).map(|item| (slot,item))
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn null_is_the_only_empty_item_case() {
        assert_eq!(slot_item::<()>(0,true,||panic!("must not read null")).unwrap(),(0,None));
        assert_eq!(slot_item(40,false,||Ok::<_,()>("{id:stone}".into())).unwrap(),(40,Some("{id:stone}".into())));
        assert!(slot_item(1,false,||Err::<String,_>(())).is_err());
    }
    #[test] fn invalid_slot_is_rejected_before_reading() {
        assert!(slot_item::<()>(-1,false,||panic!("must reject first")).is_err());
    }
}
