//! Exception objects: their class, arguments, traceback, cause and context (ADR-0004,
//! ADR-0013, EXC-01 to EXC-04).

pub(crate) mod classes;
mod handled;
mod key;
mod kind;
mod part;
mod report;
mod text;
mod traceback;
pub(crate) mod variadic;

use crate::allocator::{allocate, free};
use crate::header::{EXCEPTION_TYPE_ID, ObjectHeader};
use crate::refcount::{typy_rt_decrement, typy_rt_increment};
use crate::string::{StrObject, from_str};
use crate::tuple::TupleType;
use crate::type_object::TypeObject;

pub(crate) use key::{key_error, key_error_text};
pub use kind::ExceptionKind;
#[cfg_attr(
    test,
    allow(
        unused_imports,
        reason = "only `main` reports uncaught exceptions, and tests have no `main`"
    )
)]
pub(crate) use report::{report_callback, report_ignored, report_uncaught};
pub(crate) use text::{ExitCode, exit_code, typy_rt_exception_str};
use traceback::Traceback;

/// An exception: a heap object with the exception type ID. A class's own attributes follow
/// it, laid out as the tuple its type object describes.
#[repr(C)]
#[derive(Debug)]
pub struct ExceptionObject {
    /// The object header.
    pub header: ObjectHeader,
    /// The exception's class, at the offset an instance keeps its class.
    pub class: *const TypeObject,
    /// The text the runtime gave an exception it raised, an owned `str`; null for an
    /// exception the program built from arguments.
    pub message: *mut StrObject,
    /// The layout of the arguments the program built the exception with: a descriptor the
    /// compiler emitted, or one in the block of the arguments a call with `*` gave, freed with
    /// them (EXP-22); null for an exception the runtime raised.
    pub arguments_type: *const TupleType,
    /// The arguments, owned, laid out as `arguments_type` says; null when there are none.
    pub arguments: *mut u8,
    traceback: Traceback,
    /// The exception this one was raised from, or null.
    pub cause: *mut ExceptionObject,
    /// The exception being handled when this one was raised, or null.
    pub context: *mut ExceptionObject,
    /// Whether the context is left out of the report, as `raise ... from` sets it.
    pub suppress_context: u64,
}

/// The bytes before a class's own attributes.
pub const PREFIX: usize = core::mem::size_of::<ExceptionObject>();

impl ExceptionObject {
    /// Returns the class.
    pub(crate) fn class(&self) -> &'static TypeObject {
        // SAFETY: a class is a live, immortal type object.
        unsafe { &*self.class }
    }

    /// Returns the kind of an exception the runtime raised.
    #[cfg(test)]
    pub(crate) fn kind(&self) -> ExceptionKind {
        ExceptionKind::ALL
            .into_iter()
            .find(|kind| core::ptr::eq(kind.class(), self.class))
            .expect("an exception of a runtime class")
    }
}

/// Returns a new exception of `kind` with `message`, owned by the caller.
pub(crate) fn raise(kind: ExceptionKind, message: &str) -> *mut ExceptionObject {
    raise_with_message(kind, from_str(message))
}

/// Returns a new exception of `kind` with no arguments, as `raise StopIteration` makes, with
/// the exception being handled as its context.
pub(crate) fn raise_bare(kind: ExceptionKind) -> *mut ExceptionObject {
    let exception = new(
        kind.class(),
        core::ptr::null_mut(),
        core::ptr::null(),
        core::ptr::null_mut(),
    );
    // SAFETY: the exception is new and live.
    unsafe { typy_rt_exception_raise(exception) };
    exception
}

/// Returns a new exception of `kind` that takes over the reference to `message`, with the
/// exception being handled as its context.
pub(crate) fn raise_with_message(
    kind: ExceptionKind,
    message: *mut StrObject,
) -> *mut ExceptionObject {
    raise_class(kind.class(), message)
}

/// Returns a new exception of `class` that takes over the reference to `message`, with the
/// exception being handled as its context.
pub(crate) fn raise_class(
    class: &'static TypeObject,
    message: *mut StrObject,
) -> *mut ExceptionObject {
    let exception = new(class, message, core::ptr::null(), core::ptr::null_mut());
    // SAFETY: the exception is new and live.
    unsafe { typy_rt_exception_raise(exception) };
    exception
}

/// Returns a new exception of `class`, with every attribute of the class zero.
#[allow(
    clippy::cast_ptr_alignment,
    reason = "malloc returns memory aligned for every type"
)]
fn new(
    class: &'static TypeObject,
    message: *mut StrObject,
    arguments_type: *const TupleType,
    arguments: *mut u8,
) -> *mut ExceptionObject {
    let own = if class.fields.is_null() {
        0
    } else {
        // SAFETY: a class's descriptor lives as long as the class.
        usize::try_from(unsafe { (*class.fields).size }).unwrap_or(0)
    };
    let object = allocate(PREFIX + own).cast::<ExceptionObject>();
    let exception = ExceptionObject {
        header: ObjectHeader::new(EXCEPTION_TYPE_ID),
        class,
        message,
        arguments_type,
        arguments,
        traceback: Traceback::new(),
        cause: core::ptr::null_mut(),
        context: core::ptr::null_mut(),
        suppress_context: 0,
    };
    // SAFETY: `object` points to `PREFIX + own` writable bytes; zero attributes hold no
    // reference.
    unsafe {
        object.write(exception);
        core::ptr::write_bytes(object.cast::<u8>().add(PREFIX), 0, own);
    }
    object
}

/// Returns a new exception of `class`, not yet raised, with a copy of the arguments the
/// program built it with, laid out as `arguments_type` says; the copy takes its own
/// references, so the caller keeps its tuple.
///
/// # Safety
///
/// `class` is an exception class, `arguments_type` a descriptor the compiler emitted, and
/// `arguments` points to a live tuple of it, or is anything when the tuple has no items.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_exception_new(
    class: *const TypeObject,
    arguments_type: *const TupleType,
    arguments: *const u8,
) -> *mut ExceptionObject {
    // SAFETY: the caller passes a descriptor the compiler emitted.
    let (size, length) = unsafe { ((*arguments_type).size, (*arguments_type).length) };
    let size = usize::try_from(size).unwrap_or(0);
    let owned = if length == 0 {
        core::ptr::null_mut()
    } else {
        let owned = allocate(size);
        // SAFETY: both blocks hold `size` bytes and do not overlap, and the copy is a live
        // tuple of the descriptor.
        unsafe {
            core::ptr::copy_nonoverlapping(arguments, owned, size);
            crate::tuple::retain(arguments_type, owned.expose_provenance() as u64);
        }
        owned
    };
    // SAFETY: the caller passes a live, immortal class.
    new(
        unsafe { &*class },
        core::ptr::null_mut(),
        arguments_type,
        owned,
    )
}

/// Returns a new exception of the class of `exception`, not yet raised, with its message and a
/// copy of its arguments, each holding a reference of its own, and every attribute of the class
/// zero, as `copy` makes it before it copies the attributes (LIB-33, ADR-0152). Arguments a
/// call with `*` gave have their layout after them in their block, which the copy repeats.
///
/// # Safety
///
/// `exception` points to a live exception.
pub(crate) unsafe fn copied(exception: *const ExceptionObject) -> *mut ExceptionObject {
    // SAFETY: the caller's guarantee; a layout lies after its arguments only when the two
    // share one block, which `typy_rt_exception_from_list` made.
    unsafe {
        let source = &*exception;
        if !source.message.is_null() {
            typy_rt_increment(source.message.cast());
        }
        let (layout, arguments) = if source.arguments.is_null() {
            (source.arguments_type, core::ptr::null_mut())
        } else {
            let size = usize::try_from((*source.arguments_type).size).unwrap_or(0);
            let shared = core::ptr::eq(
                source.arguments_type.cast::<u8>(),
                source.arguments.add(size),
            );
            let length = usize::try_from((*source.arguments_type).length).unwrap_or(0);
            let block_size = if shared {
                size + core::mem::size_of::<TupleType>()
                    + length * core::mem::size_of::<crate::tuple::Field>()
            } else {
                size
            };
            let block = allocate(block_size);
            core::ptr::copy_nonoverlapping(source.arguments, block, block_size);
            let layout = if shared {
                #[allow(
                    clippy::cast_ptr_alignment,
                    reason = "the values take a multiple of eight bytes of a block malloc aligned"
                )]
                let layout = block.add(size).cast::<TupleType>();
                (*layout).fields = layout.add(1).cast::<crate::tuple::Field>();
                layout.cast_const()
            } else {
                source.arguments_type
            };
            crate::tuple::retain(layout, block.expose_provenance() as u64);
            (layout, block)
        };
        new(source.class(), source.message, layout, arguments)
    }
}

/// Gives an exception the runtime raised the arguments its `repr` shows, as eight-byte words
/// laid out by `layout`, whose references pass to the exception.
///
/// # Safety
///
/// `exception` is live and has no arguments, and `words` holds one live item per field of
/// `layout`, at offsets that are multiples of eight.
pub(crate) unsafe fn set_arguments(
    exception: *mut ExceptionObject,
    layout: &'static TupleType,
    words: &[u64],
) {
    let owned = allocate(words.len() * 8);
    // SAFETY: the block holds one word per item, aligned for every type.
    unsafe {
        #[allow(
            clippy::cast_ptr_alignment,
            reason = "malloc returns memory aligned for every type"
        )]
        core::ptr::copy_nonoverlapping(words.as_ptr(), owned.cast::<u64>(), words.len());
        (*exception).arguments_type = layout;
        (*exception).arguments = owned;
    }
}

/// Replaces the arguments of `exception` with a copy of `arguments`, laid out as
/// `arguments_type` says, as `BaseException.__init__` does when `super().__init__(...)` calls
/// it (CLS-14); the copy retains its items, and the old arguments are released.
///
/// # Safety
///
/// `exception` points to a live exception the program built, `arguments_type` is a descriptor
/// the compiler emitted, and `arguments` points to a live tuple of it, or is anything when the
/// tuple has no items.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_exception_set_arguments(
    exception: *mut ExceptionObject,
    arguments_type: *const TupleType,
    arguments: *const u8,
) {
    // SAFETY: the caller's guarantee.
    unsafe {
        let replacement = typy_rt_exception_new(
            &raw const classes::BASE_EXCEPTION,
            arguments_type,
            arguments,
        );
        let object = &mut *exception;
        let new = &mut *replacement;
        core::mem::swap(&mut object.arguments, &mut new.arguments);
        core::mem::swap(&mut object.arguments_type, &mut new.arguments_type);
        typy_rt_decrement(replacement.cast());
    }
}

/// Gives a raised exception the exception being handled as its context, unless it is that
/// exception, and cuts any link back to it from the context's own chain, as CPython does, so
/// the chain never forms a cycle.
///
/// # Safety
///
/// `exception` points to a live exception.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_exception_raise(exception: *mut ExceptionObject) {
    let handled = handled::get();
    if handled.is_null() || core::ptr::eq(handled, exception) {
        return;
    }
    // SAFETY: the handled exception and every exception in its chain are live.
    unsafe {
        let mut link = handled;
        while !(*link).context.is_null() {
            let next = (*link).context;
            if core::ptr::eq(next, exception) {
                (*link).context = core::ptr::null_mut();
                typy_rt_decrement(next.cast());
                break;
            }
            link = next;
        }
        typy_rt_increment(handled.cast());
        let old = core::mem::replace(&mut (*exception).context, handled);
        if !old.is_null() {
            typy_rt_decrement(old.cast());
        }
    }
}

/// Sets the cause of `exception` to `cause`, or to none when `cause` is null, and leaves the
/// context out of the report, as `raise exception from cause` does (EXC-04).
///
/// # Safety
///
/// `exception` points to a live exception, and `cause` is null or a live exception, which
/// `exception` takes a reference to.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_exception_set_cause(
    exception: *mut ExceptionObject,
    cause: *mut ExceptionObject,
) {
    // SAFETY: the caller's guarantee.
    unsafe {
        if !cause.is_null() {
            typy_rt_increment(cause.cast());
        }
        let old = core::mem::replace(&mut (*exception).cause, cause);
        if !old.is_null() {
            typy_rt_decrement(old.cast());
        }
        (*exception).suppress_context = 1;
    }
}

/// Raises `exception`, as `raise` does: it takes the exception being handled as its context,
/// and the result is a new reference to it, which the error path of the call carries.
///
/// # Safety
///
/// `exception` points to a live exception.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_exception_throw(
    exception: *mut ExceptionObject,
) -> *mut ExceptionObject {
    // SAFETY: the caller's guarantee.
    unsafe {
        typy_rt_exception_raise(exception);
        typy_rt_increment(exception.cast());
    }
    exception
}

/// Returns the class of `exception`, as `type(exception)` gives it.
///
/// # Safety
///
/// `exception` points to a live exception.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_exception_class(
    exception: *const ExceptionObject,
) -> *const TypeObject {
    // SAFETY: the caller's guarantee.
    unsafe { (*exception).class }
}

/// Returns `repr(exception)` when `repr` is the `int` word of 1, and `str(exception)` when it
/// is that of 0, through the exception's class, so a class's own `__str__` and `__repr__`
/// are called whatever the static type (EXC-08).
///
/// # Safety
///
/// `exception` points to a live exception.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_exception_text(
    exception: *mut ExceptionObject,
    repr: i64,
) -> crate::Raising<*mut StrObject> {
    // SAFETY: the caller's guarantee.
    let class = unsafe { (*exception).class() };
    let writer = if crate::word::inline_value(repr) == 0 {
        class.str.or(class.repr)
    } else {
        class.repr
    };
    match writer {
        // SAFETY: the class's function takes an exception of the class.
        Some(writer) => unsafe { writer(exception.cast()) },
        None => crate::Raising::ok(from_str(class.name())),
    }
}

/// Starts handling `exception` in an `except` clause, and returns the exception handled
/// before, which `typy_rt_exception_leave` restores when the clause ends.
///
/// # Safety
///
/// `exception` points to a live exception that outlives the clause.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_exception_enter(
    exception: *mut ExceptionObject,
) -> *mut ExceptionObject {
    handled::replace(exception)
}

/// Returns the exception being handled, borrowed, or null.
pub(crate) fn handled_exception() -> *mut ExceptionObject {
    handled::get()
}

/// Ends an `except` clause, restoring the exception handled before it.
///
/// # Safety
///
/// `previous` is the value `typy_rt_exception_enter` returned for the clause.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_exception_leave(previous: *mut ExceptionObject) {
    handled::replace(previous);
}

/// Returns a new reference to the exception being handled, for a bare `raise` (EXC-07).
///
/// # Safety
///
/// An `except` clause is running, so an exception is being handled.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_exception_handled() -> *mut ExceptionObject {
    let handled = handled::get();
    // SAFETY: the caller's guarantee; the clause keeps the exception alive.
    unsafe { typy_rt_increment(handled.cast()) };
    handled
}

/// Returns whether `exception` is of `class` or of a class derived from it, as `except class`
/// matches (EXC-01).
///
/// # Safety
///
/// `exception` points to a live exception and `class` to a live type object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_exception_matches(
    exception: *const ExceptionObject,
    class: *const TypeObject,
) -> bool {
    // SAFETY: the caller's guarantee.
    unsafe { classes::derives_from((*exception).class(), &*class) }
}

/// Returns the class of an exception.
///
/// # Safety
///
/// `exception` points to a live exception.
pub(crate) unsafe fn class_of(exception: *const ExceptionObject) -> &'static TypeObject {
    // SAFETY: the caller's guarantee.
    unsafe { (*exception).class() }
}

/// Frees an exception whose last reference is gone, with its message, arguments, traceback,
/// cause, context and attributes.
///
/// # Safety
///
/// `exception` points to a live exception that nothing else refers to.
pub(crate) unsafe fn destroy(exception: *mut ExceptionObject) {
    // SAFETY: the exception is live and owns everything it points to.
    unsafe {
        let object = &mut *exception;
        if !object.message.is_null() {
            typy_rt_decrement(object.message.cast());
        }
        if !object.arguments.is_null() {
            crate::tuple::release(
                object.arguments_type,
                object.arguments.expose_provenance() as u64,
            );
            free(object.arguments);
        }
        object.traceback.release();
        for link in [object.cause, object.context] {
            if !link.is_null() {
                typy_rt_decrement(link.cast());
            }
        }
        // A class's attributes go first first, as an instance's do (FUN-11).
        let fields = object.class().fields;
        if !fields.is_null() {
            crate::tuple::release_first(
                fields,
                (exception.expose_provenance() + PREFIX) as u64,
                usize::MAX,
            );
        }
    }
    free(exception.cast());
}

/// Keeps the object whose bits are `value` with the exception's traceback, which takes over
/// the reference: a variable of a function the exception leaves, or an argument of the call
/// that raised it, which CPython's traceback keeps alive with its frame (FUN-11, ADR-0070).
/// The bits 0, `None`, keep nothing.
///
/// # Safety
///
/// `exception` points to a live exception, and `value` is 0 or the address of a live object
/// whose reference the caller gives up.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_exception_keep(exception: *mut ExceptionObject, value: u64) {
    if value == 0 {
        return;
    }
    let object =
        core::ptr::with_exposed_provenance_mut::<ObjectHeader>(usize::try_from(value).unwrap_or(0));
    // A variable that holds the exception itself, as `raise error` of a local does, is not
    // kept: the traceback is the exception's own, so it would hold the exception forever,
    // where CPython's collector frees the cycle. The raise holds the exception meanwhile.
    if object == exception.cast() {
        // SAFETY: the caller gave up a reference to the live exception.
        unsafe { crate::refcount::typy_rt_decrement(object) };
        return;
    }
    // SAFETY: the caller's guarantee.
    unsafe { (*exception).traceback.keep(object) };
}

/// Adds the frame a raising call is in to the exception's traceback: function name, file name and line, as C strings.
///
/// # Safety
///
/// `exception` points to a live exception; `function` and `file` point to static, null-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_traceback_add(
    exception: *mut ExceptionObject,
    function: *const u8,
    file: *const u8,
    line: u32,
) {
    // SAFETY: the caller passes a live exception and static strings.
    unsafe { (*exception).traceback.push(function, file, line) };
}

#[cfg(test)]
mod tests;
