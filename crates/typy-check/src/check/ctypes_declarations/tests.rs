//! Tests of reading a module's `ctypes` declarations.

use typy_diagnostics::{Diagnostics, FileId};
use typy_source::{PythonFloor, SourceFile, parse};

use std::sync::Arc;

use super::{ModuleDeclarations, ReadModule, Restype, read};
use crate::ctypes::{CData, CType, StructureClass, StructureField};

/// Reads `source` as the module `name`, after the structures earlier modules declared.
fn read_module(
    name: &str,
    source: &str,
    structures: &mut Vec<Arc<StructureClass>>,
) -> (
    ModuleDeclarations,
    Vec<String>,
    Vec<typy_source::syntax::Stmt>,
) {
    let file = SourceFile::from_text(FileId(0), format!("{name}.py").into(), source);
    let mut tree = parse(&file, PythonFloor::V3_12).unwrap();
    let mut diagnostics = Diagnostics::new();
    let package = typy_source::ModuleName::new("tools").unwrap();
    let module = ReadModule {
        name,
        package: Some(&package),
    };
    let found = read(&module, &mut tree.body, structures, &mut diagnostics);
    let messages = diagnostics
        .iter()
        .map(|diagnostic| format!("{} {}", diagnostic.code(), diagnostic.message()))
        .collect();
    (found, messages, tree.body)
}

/// Returns the declarations of `source`, the codes and messages of its diagnostics, and how
/// many statements stay in the module.
fn declarations(source: &str) -> (ModuleDeclarations, Vec<String>, usize) {
    let (found, messages, body) = read_module("app", source, &mut Vec::new());
    (found, messages, body.len())
}

#[test]
fn a_library_and_its_functions_are_read_and_their_declarations_leave_the_module() {
    let (found, messages, left) = declarations(
        "import ctypes\n\
         libm = ctypes.CDLL(\"libm.so.6\")\n\
         libm.cbrt.argtypes = [ctypes.c_double]\n\
         libm.cbrt.restype = ctypes.c_double\n\
         libm.labs.argtypes = (ctypes.c_long,)\n\
         libm.labs.restype = None\n\
         print(libm.cbrt(27.0))\n",
    );
    assert_eq!(messages, Vec::<String>::new());
    assert_eq!(left, 3);
    assert_eq!(found.libraries.len(), 1);
    assert_eq!(found.libraries[0].variable, "libm");
    assert_eq!(found.libraries[0].name.as_deref(), Some("libm.so.6"));
    let cbrt = found.function("libm", "cbrt").unwrap();
    assert_eq!(
        cbrt.parameters.as_deref(),
        Some(&[CData::Scalar(CType::Double)][..])
    );
    assert_eq!(cbrt.result, Some(Restype::Of(CData::Scalar(CType::Double))));
    assert_eq!(
        found.function("libm", "labs").unwrap().result,
        Some(Restype::Void)
    );
}

#[test]
fn every_way_of_naming_ctypes_and_loading_a_library_is_read() {
    let (found, messages, _) = declarations(
        "import ctypes as C\n\
         from ctypes import CDLL as Library, cdll, c_int, c_char_p as text\n\
         one = Library(\"libc.so.6\")\n\
         two = cdll.LoadLibrary(\"libm.so.6\")\n\
         three = C.cdll.LoadLibrary(\"libz.so.1\")\n\
         one.strlen.argtypes = [text]\n\
         one.strlen.restype = C.c_size_t\n\
         two.abs.argtypes = [c_int]\n",
    );
    assert_eq!(messages, Vec::<String>::new());
    let names: Vec<Option<&str>> = found
        .libraries
        .iter()
        .map(|library| library.name.as_deref())
        .collect();
    assert_eq!(
        names,
        [Some("libc.so.6"), Some("libm.so.6"), Some("libz.so.1")]
    );
    let strlen = found.function("one", "strlen").unwrap();
    assert_eq!(
        strlen.parameters.as_deref(),
        Some(&[CData::Scalar(CType::CharPointer)][..])
    );
    assert_eq!(
        strlen.result,
        Some(Restype::Of(CData::Scalar(CType::UInt64)))
    );
    assert_eq!(found.function("two", "abs").unwrap().result, None);
}

#[test]
fn ffi_14_cdll_of_none_is_a_library_without_a_name() {
    let (found, messages, _) = declarations(
        "import ctypes\n\
         own = ctypes.CDLL(None)\n\
         also = ctypes.cdll.LoadLibrary(None)\n\
         own.labs.argtypes = [ctypes.c_long]\n\
         own.labs.restype = ctypes.c_long\n",
    );
    assert_eq!(messages, Vec::<String>::new());
    let names: Vec<Option<&str>> = found
        .libraries
        .iter()
        .map(|library| library.name.as_deref())
        .collect();
    assert_eq!(names, [None, None]);
    assert!(found.function("own", "labs").is_some());
}

#[test]
fn each_declaration_ctypes_would_not_run_alike_is_e0430() {
    for (source, message) in [
        (
            "lib = ctypes.CDLL(name)\n",
            "a library is named by one string literal",
        ),
        (
            "lib = ctypes.CDLL(\"a\", mode=1)\n",
            "a library is named by one string literal",
        ),
        (
            "lib = ctypes.CDLL(None, mode=1)\n",
            "a library is named by one string literal",
        ),
        (
            "lib = ctypes.CDLL(None, None)\n",
            "or by `None`, the C library every program links",
        ),
        (
            "lib = ctypes.CDLL(\"a\")\nlib.f.argtypes = [ctypes.c_longdouble]\n",
            "this is not one of the `ctypes` types TyPy compiles",
        ),
        (
            "lib = ctypes.CDLL(\"a\")\nlib.f.argtypes = types\n",
            "`argtypes` is assigned a list or tuple of `ctypes` types",
        ),
        (
            "lib = ctypes.CDLL(\"a\")\nlib.f.restype = int\n",
            "this is not one of the `ctypes` types TyPy compiles",
        ),
        (
            "lib = ctypes.CDLL(\"a\")\nlib.f.restype = None\nlib.f.restype = None\n",
            "`lib.f.restype` is assigned again",
        ),
    ] {
        let (_, messages, _) = declarations(&format!("import ctypes\n{source}"));
        assert_eq!(messages.len(), 1, "{source}: {messages:?}");
        assert!(messages[0].starts_with("E0430 "), "{messages:?}");
        assert!(messages[0].contains(message), "{source}: {messages:?}");
    }
}

#[test]
fn a_module_without_ctypes_is_left_alone() {
    let (found, messages, left) = declarations("lib = CDLL(\"a\")\nlib.f.argtypes = []\n");
    assert_eq!(found, ModuleDeclarations::default());
    assert_eq!(messages, Vec::<String>::new());
    assert_eq!(left, 2);
}

#[test]
fn statements_that_are_not_declarations_stay_in_the_module() {
    let (found, messages, left) = declarations(
        "import ctypes\n\
         import ctypes.util as helpers\n\
         from .ctypes import CDLL as Relative\n\
         lib = ctypes.CDLL(\"libc.so.6\")\n\
         other.f.argtypes = [ctypes.c_int]\n\
         lib.f.g.argtypes = [ctypes.c_int]\n\
         lib.f.signature = [ctypes.c_int]\n\
         lib.argtypes = [ctypes.c_int]\n\
         first = second = ctypes.CDLL(\"libm.so.6\")\n\
         name = ctypes.c_int\n",
    );
    assert_eq!(messages, Vec::<String>::new());
    assert_eq!(found.libraries.len(), 1);
    assert_eq!(found.functions, Vec::new());
    assert_eq!(left, 10);
}

#[test]
fn a_declaration_whose_value_is_refused_still_counts_as_made() {
    let (found, messages, _) = declarations(
        "import ctypes\n\
         lib = ctypes.CDLL(\"libc.so.6\")\n\
         lib.f.argtypes = [ctypes.py_object]\n\
         lib.f.restype = ctypes.c_longdouble\n",
    );
    assert_eq!(messages.len(), 2, "{messages:?}");
    let f = found.function("lib", "f").unwrap();
    assert_eq!(f.parameters.as_deref(), Some(&[][..]));
    assert_eq!(f.result, Some(Restype::Void));
}

#[test]
fn a_pointer_type_is_read_by_pointer_or_by_a_name_bound_to_one_before() {
    let (found, messages, left) = declarations(
        "import ctypes\n\
         from ctypes import POINTER, c_double\n\
         libm = ctypes.CDLL(\"libm.so.6\")\n\
         IntPointer = ctypes.POINTER(ctypes.c_int)\n\
         Real = c_double\n\
         libm.frexp.argtypes = [Real, IntPointer]\n\
         libm.frexp.restype = Real\n\
         libm.find.argtypes = [POINTER(c_double)]\n\
         libm.find.restype = POINTER(ctypes.c_int32)\n",
    );
    assert_eq!(messages, Vec::<String>::new());
    // The two bindings of names stay, with the imports and the library.
    assert_eq!(left, 5);
    let int_pointer = CData::Pointer(Box::new(CData::Scalar(CType::Int32)));
    let frexp = found.function("libm", "frexp").unwrap();
    assert_eq!(
        frexp.parameters.as_deref(),
        Some(&[CData::Scalar(CType::Double), int_pointer.clone()][..])
    );
    let find = found.function("libm", "find").unwrap();
    assert_eq!(
        find.parameters.as_deref(),
        Some(&[CData::Pointer(Box::new(CData::Scalar(CType::Double)))][..])
    );
    assert_eq!(find.result, Some(Restype::Of(int_pointer)));
}

#[test]
fn a_pointer_type_ctypes_has_that_typy_does_not_compile_is_refused() {
    for (source, message) in [
        (
            "lib.f.argtypes = [ctypes.POINTER(ctypes.c_int, 2)]\n",
            "E0430 `POINTER` takes one `ctypes` type",
        ),
        (
            "lib.f.argtypes = [ctypes.POINTER(ctypes.c_longdouble)]\n",
            "E0430 this is not one of the `ctypes` types TyPy compiles",
        ),
        (
            "lib.f.restype = ctypes.c_int * 3\n",
            "E0430 this is not one of the `ctypes` types TyPy compiles",
        ),
    ] {
        let (_, messages, _) = declarations(&format!(
            "import ctypes\nlib = ctypes.CDLL(\"lib.so\")\n{source}"
        ));
        assert!(
            messages.iter().any(|each| each.starts_with(message)),
            "{source}: {messages:?}"
        );
    }
}

#[test]
fn a_structure_class_is_laid_out_and_its_statement_binds_its_name_to_it() {
    let mut structures = Vec::new();
    let (_, messages, _) = read_module(
        "tools.shapes",
        "import ctypes\n\
         class Point(ctypes.Structure):\n    _fields_ = [(\"x\", ctypes.c_int), (\"y\", ctypes.c_double)]\n",
        &mut structures,
    );
    assert_eq!(messages, Vec::<String>::new());
    let (found, messages, body) = read_module(
        "app",
        "import ctypes\nfrom ctypes import Structure, POINTER\n\
         import tools.shapes as shapes\nfrom .shapes import Point\n\
         Row = ctypes.c_int * 3\n\
         class Box(Structure):\n    \"\"\"A box.\"\"\"\n    pass\n    \
         _fields_ = ((\"corner\", Point), (\"far\", shapes.Point), (\"cells\", Row), \
         (\"next\", POINTER(Point)), (\"many\", 2 * Point))\n\
         class Empty(ctypes.Structure):\n    pass\n\
         lib = ctypes.CDLL(\"lib.so\")\n\
         lib.f.argtypes = [Box, POINTER(Box), shapes.Point]\nlib.f.restype = Point\n",
        &mut structures,
    );
    assert_eq!(messages, Vec::<String>::new());
    assert_eq!(structures.len(), 3);
    let point = CData::Structure(Arc::clone(&structures[0]));
    let boxed = &structures[1];
    assert_eq!((boxed.name.as_str(), boxed.module.as_str()), ("Box", "app"));
    let offsets: Vec<u64> = boxed.fields().iter().map(|field| field.offset).collect();
    assert_eq!(offsets, [0, 16, 32, 48, 56]);
    assert_eq!(boxed.size(), 88);
    assert_eq!(
        boxed.fields()[3].class(),
        CData::Pointer(Box::new(point.clone()))
    );
    assert_eq!(
        boxed.fields()[4].class(),
        CData::Array(Box::new(point.clone()), Some(2))
    );
    assert_eq!(structures[2].size(), 0);
    let declared = found.function("lib", "f").unwrap();
    assert_eq!(declared.result, Some(Restype::Of(point)));
    // The class statement became `Box = <structure 1>`.
    let bound = body.iter().any(|statement| {
        matches!(statement, typy_source::syntax::Stmt::Assign { targets, value, .. }
            if matches!(targets.as_slice(), [typy_source::syntax::Expr::Name { id, .. }] if id == "Box")
                && matches!(value, typy_source::syntax::Expr::Name { id, .. } if super::hidden_id(id) == Some(1)))
    });
    assert!(bound, "{body:?}");
    assert_eq!(super::hidden_id("<structure x>"), None);
    assert_eq!(super::hidden_id("Box"), None);
}

#[test]
fn ffi_10_pointers_and_arrays_nest_and_a_final_name_gives_a_length() {
    let mut structures = Vec::new();
    let (found, messages, _) = read_module(
        "app",
        "import ctypes\nfrom typing import Final\n\
         SIZE: Final = 3\n\
         WIDE: Final[int] = SIZE * 2 + 1\n\
         class Grid(ctypes.Structure):\n    _fields_ = [(\"name\", ctypes.c_char * WIDE), \
         (\"cells\", (ctypes.c_int * 2) * SIZE), \
         (\"rows\", ctypes.POINTER(ctypes.c_int * 2)), \
         (\"next\", ctypes.POINTER(ctypes.POINTER(ctypes.c_int)))]\n\
         lib = ctypes.CDLL(\"lib.so\")\n\
         lib.f.argtypes = [ctypes.POINTER(ctypes.POINTER(ctypes.c_char))]\n\
         lib.f.restype = ctypes.POINTER(ctypes.c_wchar_p)\n",
        &mut structures,
    );
    assert_eq!(messages, Vec::<String>::new());
    let int = CData::Scalar(CType::Int32);
    let pair = CData::Array(Box::new(int.clone()), Some(2));
    let grid = &structures[0];
    let classes: Vec<CData> = grid.fields().iter().map(StructureField::class).collect();
    assert_eq!(
        classes,
        [
            CData::Array(Box::new(CData::Scalar(CType::Char)), Some(7)),
            CData::Array(Box::new(pair.clone()), Some(3)),
            CData::Pointer(Box::new(pair)),
            CData::Pointer(Box::new(CData::Pointer(Box::new(int)))),
        ]
    );
    assert_eq!(grid.size(), 48);
    let declared = found.function("lib", "f").unwrap();
    let char_pointer = CData::Pointer(Box::new(CData::Scalar(CType::Char)));
    assert_eq!(
        declared.parameters.as_deref(),
        Some(&[CData::Pointer(Box::new(char_pointer))][..])
    );
}

#[test]
#[allow(clippy::too_many_lines, reason = "one row per refused form")]
fn each_part_of_a_structure_class_typy_does_not_compile_is_refused() {
    for (source, message) in [
        (
            "class S(ctypes.Structure):\n    _fields_ = [(\"x\", ctypes.c_int)]\n    def __eq__(self, other: object) -> bool:\n        return True\n",
            "E0201 the special method `__eq__` of a structure class is planned for TyPy 1.0 (FFI-16)",
        ),
        (
            "class S(ctypes.Structure):\n    _fields_ = [(\"x\", ctypes.c_double, 3)]\n",
            "E0430 bit fields not allowed for type c_double",
        ),
        (
            "class S(ctypes.Structure):\n    _fields_ = [(\"x\", ctypes.c_int, bits)]\n",
            "E0430 number of bits invalid for bit field 'x'",
        ),
        (
            "@decorate\nclass S(ctypes.Structure):\n    pass\n",
            "E0201 a `Structure` or `Union` subclass with decorators, keywords or type parameters",
        ),
        (
            "class S(ctypes.Structure):\n    _fields_ = [(\"x\", ctypes.c_int), (\"x\", ctypes.c_int)]\n",
            "E0430 the field `x` is listed twice",
        ),
        (
            "class S(ctypes.Structure):\n    _fields_ = fields\n",
            "E0430 `_fields_` is a list of `(name, type)` pairs written where it is assigned",
        ),
        (
            "class S(ctypes.Structure):\n    _fields_ = [x]\n",
            "E0430 each item of `_fields_` is a `(name, type)` pair or a `(name, type, bits)`",
        ),
        (
            "class S(ctypes.Structure):\n    _fields_ = [(name, ctypes.c_int)]\n",
            "E0430 a field is named by a string literal",
        ),
        (
            "class S(ctypes.Structure):\n    _fields_ = [(\"x\", ctypes.c_longdouble)]\n",
            "E0430 this is not one of the `ctypes` types TyPy compiles",
        ),
        (
            "class S(ctypes.Structure):\n    pass\nclass T(S, ctypes.Union):\n    pass\n",
            "E0201 a `Structure` or `Union` subclass with several bases is planned for TyPy 2.0",
        ),
        (
            "class S(ctypes.Structure, metaclass=Meta):\n    pass\n",
            "E0201 a `Structure` or `Union` subclass with decorators, keywords or type parameters",
        ),
        (
            "class S[T](ctypes.Structure):\n    pass\n",
            "E0201 a `Structure` or `Union` subclass with decorators, keywords or type parameters",
        ),
        (
            "class S(ctypes.Structure):\n    pass\n    \"\"\"Late.\"\"\"\n",
            "E0201 a statement other than a `def` or an assignment to one name in a structure",
        ),
        (
            "class S(ctypes.Structure):\n    _fields_ = []\n    _fields_ = []\n",
            "E0430 `_fields_` is assigned twice in the class",
        ),
        (
            "class S(ctypes.Structure):\n    _pack_ = -1\n    _fields_ = []\n",
            "E0430 _pack_ must be a non-negative integer",
        ),
        (
            "class S(ctypes.Structure):\n    _align_ = size\n    _fields_ = []\n",
            "E0430 _align_ must be an integer",
        ),
        (
            "class S(ctypes.Structure):\n    _layout_ = \"x\"\n    _fields_ = []\n",
            "E0430 unknown _layout_: 'x'",
        ),
        (
            "class S(ctypes.Structure):\n    _layout_ = layout\n    _fields_ = []\n",
            "E0430 `_layout_` is a string literal",
        ),
        (
            "class S(ctypes.Structure):\n    _anonymous_ = names\n    _fields_ = []\n",
            "E0430 `_anonymous_` is a list of field names written in the class",
        ),
        (
            "class S(ctypes.Structure):\n    _anonymous_ = (\"x\",)\n",
            "E0430 `_anonymous_` names fields of the class's own `_fields_`",
        ),
        (
            "class S(ctypes.Structure):\n    _anonymous_ = (\"x\",)\n    _fields_ = [(\"x\", ctypes.c_int)]\n",
            "E0430 `_anonymous_` names `x`, which is no field of a structure or union class",
        ),
        (
            "class S(ctypes.Structure):\n    pass\nS._fields_ = []\nS._fields_ = []\n",
            "E0430 _fields_ is final",
        ),
        (
            "class S(ctypes.Structure):\n    pass\nclass T(ctypes.Structure):\n    _fields_ = [(\"s\", S)]\nS._fields_ = []\n",
            "E0430 the field `s` holds a class whose `_fields_` are not assigned yet",
        ),
        (
            "class S(ctypes.Structure):\n    pass\nclass T(S):\n    pass\nS._fields_ = []\n",
            "E0430 the class `S` is derived from before its `_fields_` are assigned",
        ),
        (
            "class S(ctypes.Structure):\n    @decorate\n    def m(self) -> None:\n        pass\n",
            "E0201 a decorator other than `staticmethod`, `classmethod`, `property`",
        ),
        (
            "class S(ctypes.Structure):\n    def m() -> None:\n        pass\n",
            "E0430 the method `m` takes no object or class first",
        ),
        (
            "class S(ctypes.Structure):\n    @x.setter\n    def x(self, v: int) -> None:\n        pass\n",
            "E0430 the setter of `x` comes before its property",
        ),
        (
            "class S(ctypes.Structure):\n    def m(self) -> None:\n        pass\n    def m(self) -> None:\n        pass\n",
            "E0201 `m` defined twice in a structure class is planned for TyPy 1.0 (FFI-16)",
        ),
        (
            "class S(ctypes.Structure):\n    def m(self) -> None:\n        pass\nclass T(S):\n    def m(self) -> None:\n        pass\n",
            "E0201 `m` defined again in a class derived from a structure is planned for TyPy 1.0",
        ),
        (
            "class S(ctypes.Structure):\n    _fields_ = [(\"x\", tools.shapes.Point)]\n",
            "E0430 this is not one of the `ctypes` types TyPy compiles",
        ),
        (
            "from .shapes import Missing\nclass S(ctypes.Structure):\n    _fields_ = [(\"x\", Missing)]\n",
            "E0430 this is not one of the `ctypes` types TyPy compiles",
        ),
        (
            "from tools import shapes\nclass S(ctypes.Structure):\n    _fields_ = [(\"x\", shapes.Point)]\n",
            "E0430 this is not one of the `ctypes` types TyPy compiles",
        ),
        (
            "size = 2\nclass S(ctypes.Structure):\n    _fields_ = [(\"x\", ctypes.c_int * size)]\n",
            "E0430 the length of an array in a declaration is an integer known when the program \
             compiles",
        ),
        (
            "class S(ctypes.Structure):\n    _fields_ = [(\"x\", ctypes.c_int * 5000000000)]\n",
            "E0430 an array of 5000000000 items is not one TyPy lays out",
        ),
        (
            "lib = ctypes.CDLL(\"lib.so\")\nlib.f.argtypes = [ctypes.POINTER(type=ctypes.c_int)]\n",
            "E0430 `POINTER` takes one `ctypes` type",
        ),
    ] {
        let (_, messages, _) = declarations(&format!("import ctypes\n{source}"));
        assert!(
            messages.iter().any(|each| each.starts_with(message)),
            "{source}: {messages:?}"
        );
    }
}

#[test]
fn other_statements_of_a_module_that_declares_structures_stay_as_they_are() {
    let (_, messages, body) = declarations(
        "import ctypes\nfrom ....far import Thing\n\
         class Plain:\n    pass\n\
         first = second = ctypes.c_int\n\
         class S(ctypes.Structure):\n    pass\n",
    );
    assert_eq!(messages, Vec::<String>::new());
    assert_eq!(body, 5);
}
