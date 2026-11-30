//! The classes that satisfy each protocol, which the test of one class deriving from another
//! takes into account, so an instance converts to a protocol it satisfies as it converts to a
//! base (GEN-10, ADR-0041). The table belongs to one check: a `FitsScope` sets it and clears it
//! when it ends, also after a failure.

use std::cell::RefCell;
use std::collections::BTreeSet;

use crate::typed::ClassId;
use crate::types::Type;

thread_local! {
    /// Each pair of a class and a protocol it satisfies, while a scope is open.
    static FITS: RefCell<BTreeSet<(ClassId, ClassId)>> = const { RefCell::new(BTreeSet::new()) };
    /// Each pair of a built-in type and a protocol its values satisfy, while a scope is open
    /// (GEN-17).
    static BUILTINS: RefCell<Vec<(Type, ClassId)>> = const { RefCell::new(Vec::new()) };
}

/// The table of fits of one check, cleared when the scope ends.
#[must_use = "the table is cleared when the scope is dropped"]
pub(crate) struct FitsScope {
    /// The table the scope replaced, put back when it ends.
    before: BTreeSet<(ClassId, ClassId)>,
    /// The table of iterator classes it replaced, put back too (TYP-20).
    iterations: std::collections::BTreeMap<ClassId, crate::iterator_fits::Iteration>,
    /// The table of the classes' bases it replaced, put back too (CLS-18).
    bases: std::collections::BTreeMap<ClassId, Vec<ClassId>>,
    /// The table of built-in types' fits it replaced, put back too (GEN-17).
    builtins: Vec<(Type, ClassId)>,
}

impl FitsScope {
    /// Opens a scope whose table holds `fits`, each a class and a protocol it satisfies, and
    /// whose table of iterator classes is empty.
    pub(crate) fn new(fits: impl IntoIterator<Item = (ClassId, ClassId)>) -> Self {
        let table: BTreeSet<(ClassId, ClassId)> = fits.into_iter().collect();
        let before = FITS.with(|cell| cell.replace(table));
        let iterations = crate::iterator_fits::take();
        let bases = crate::class_bases::take();
        let builtins = BUILTINS.with(RefCell::take);
        Self {
            before,
            iterations,
            bases,
            builtins,
        }
    }
}

/// The classes of a checked program that satisfy its protocols and its iterator classes, put
/// back while a later stage, such as lowering, reads the program's types (ADR-0041, TYP-20).
#[must_use = "the tables are cleared when the scope is dropped"]
pub struct ProgramScope {
    /// The check's scope, whose drop clears the tables again.
    _scope: FitsScope,
}

impl ProgramScope {
    /// Opens a scope with the tables of `program`.
    pub fn open(program: &crate::typed::TypedProgram) -> Self {
        let scope = FitsScope::new(program.fits.protocols.iter().copied());
        crate::iterator_fits::reset(&program.fits.iterations);
        crate::class_bases::reset(&program.fits.bases);
        reset_builtins(&program.fits.builtins);
        Self { _scope: scope }
    }
}

impl Drop for FitsScope {
    fn drop(&mut self) {
        let before = std::mem::take(&mut self.before);
        FITS.with(|cell| cell.replace(before));
        crate::iterator_fits::reset(&self.iterations);
        crate::class_bases::reset(&self.bases);
        let builtins = std::mem::take(&mut self.builtins);
        BUILTINS.with(|cell| cell.replace(builtins));
    }
}

/// Returns true when `class` satisfies `protocol` in the open scope.
pub(crate) fn fits(class: ClassId, protocol: ClassId) -> bool {
    FITS.with(|cell| cell.borrow().contains(&(class, protocol)))
}

/// Notes in the open scope that `class` satisfies `protocol`.
pub(crate) fn note(class: ClassId, protocol: ClassId) {
    FITS.with(|cell| {
        cell.borrow_mut().insert((class, protocol));
    });
}

/// Takes back a note that `class` satisfies `protocol`, made while the pair was checked, so a
/// protocol named in its own methods' signatures is satisfied as it is assumed (GEN-17).
pub(crate) fn forget(class: ClassId, protocol: ClassId) {
    FITS.with(|cell| {
        cell.borrow_mut().remove(&(class, protocol));
    });
}

/// Returns true when the values of the built-in type `ty` satisfy `protocol` in the open
/// scope (GEN-17).
pub(crate) fn builtin_fits(ty: &Type, protocol: ClassId) -> bool {
    BUILTINS.with(|cell| {
        cell.borrow()
            .iter()
            .any(|(each, fitted)| *fitted == protocol && each == ty)
    })
}

/// Notes in the open scope that the values of the built-in type `ty` satisfy `protocol`.
pub(crate) fn note_builtin(ty: &Type, protocol: ClassId) {
    BUILTINS.with(|cell| cell.borrow_mut().push((ty.clone(), protocol)));
}

/// Makes the open scope's table of built-in types' fits hold `fits` alone.
pub(crate) fn reset_builtins(fits: &[(Type, ClassId)]) {
    BUILTINS.with(|cell| cell.borrow_mut().clone_from(&fits.to_vec()));
}

/// Makes the open scope's table hold `fits` alone: a check that starts again, or a first look
/// at a module body, whose copies' IDs are given back, starts from them.
pub(crate) fn reset(fits: &BTreeSet<(ClassId, ClassId)>) {
    FITS.with(|cell| cell.borrow_mut().clone_from(fits));
}

#[cfg(test)]
mod tests;
