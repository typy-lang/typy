//! Tests of releasing long chains without nesting deeper than `DEPTH`.

use super::{DEPTH, Turn, enter, leave, next};
use crate::list::{ItemKind, ListObject, new_list, typy_rt_list_append};
use crate::refcount::typy_rt_decrement;

/// Returns a chain of `length` lists, each holding the one made before it, and the first list
/// made, which the caller keeps a reference to.
fn chain(length: usize) -> (*mut ListObject, *mut ListObject) {
    let first = new_list(ItemKind::Object, 0);
    // SAFETY: the first list is live; the test keeps its reference to the end.
    unsafe { crate::refcount::typy_rt_increment(first.cast()) };
    let mut head = first;
    for _ in 1..length {
        let next = new_list(ItemKind::Object, 0);
        // SAFETY: both lists are live; `next` takes a reference to `head`, and the loop's own
        // reference to `head` is dropped.
        unsafe {
            typy_rt_list_append(next, head.expose_provenance() as u64);
            typy_rt_decrement(head.cast());
        }
        head = next;
    }
    (head, first)
}

#[test]
fn a_chain_far_deeper_than_the_depth_is_released_whole() {
    let length = if cfg!(miri) { DEPTH * 4 } else { 1_000_000 };
    let (head, first) = chain(length);
    // SAFETY: the head's last reference goes, then the first list's, which the release of the
    // chain left with the test's reference alone.
    unsafe {
        assert_eq!((*first).header.reference_count, 2);
        typy_rt_decrement(head.cast());
        assert_eq!((*first).header.reference_count, 1);
        typy_rt_decrement(first.cast());
    }
    assert!(next().is_null());
}

#[test]
fn releases_nest_up_to_the_depth_and_the_rest_wait_last_in_first_out() {
    let objects: [_; 3] = core::array::from_fn(|_| new_list(ItemKind::Object, 0).cast());
    assert!(matches!(enter(objects[0]), Turn::Outermost));
    for _ in 1..DEPTH {
        assert!(matches!(enter(objects[0]), Turn::Nested));
    }
    assert!(matches!(enter(objects[1]), Turn::Waits));
    assert!(matches!(enter(objects[2]), Turn::Waits));
    for _ in 0..DEPTH {
        leave();
    }
    assert_eq!(next(), objects[2]);
    assert_eq!(next(), objects[1]);
    assert!(next().is_null());
    for object in objects {
        // SAFETY: each list is live and its one reference goes.
        unsafe { typy_rt_decrement(object) };
    }
}
