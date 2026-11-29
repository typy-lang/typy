//! Tests of how the checker types `ctypes` declarations, calls and objects, through the
//! public API: the program it gives, and the diagnostics of each use TyPy does not compile
//! (FFI-01 to FFI-03, FFI-09, FFI-10, ADR-0047, ADR-0048).

use camino::Utf8PathBuf;
use typy_check::{CData, CType, TypeChecker};
use typy_source::{Project, ProjectSettings};

const DECLARED: &str = "\
import ctypes
from ctypes import c_int

libc = ctypes.CDLL(\"libc.so.6\")
libc.abs.argtypes = [c_int]
libc.abs.restype = c_int
libc.puts.argtypes = [ctypes.c_char_p]
libc.puts.restype = None
";

/// Returns the code and message of each diagnostic of `source` after `DECLARED`.
fn refused(source: &str) -> Vec<String> {
    let root = Utf8PathBuf::from_path_buf(tempfile_root()).unwrap();
    std::fs::write(root.join("app.py"), format!("{DECLARED}{source}")).unwrap();
    let project = Project::load(&root.join("app.py"), ProjectSettings::new(root.clone())).unwrap();
    let found = match TypeChecker::check(&project) {
        Ok(_) => Vec::new(),
        Err(diagnostics) => diagnostics
            .iter()
            .map(|diagnostic| format!("{} {}", diagnostic.code(), diagnostic.message()))
            .collect(),
    };
    let _ = std::fs::remove_dir_all(&root);
    found
}

fn tempfile_root() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let root = std::env::temp_dir().join(format!(
        "typy-ctypes-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn a_declared_function_is_a_typed_c_call() {
    assert_eq!(
        crate::common::app(&format!("{DECLARED}print(libc.abs(-3), libc.puts(b'x'))\n")),
        Vec::<String>::new()
    );
    let root = Utf8PathBuf::from_path_buf(tempfile_root()).unwrap();
    std::fs::write(
        root.join("app.py"),
        format!("{DECLARED}print(libc.abs(-3))\n"),
    )
    .unwrap();
    let project = Project::load(&root.join("app.py"), ProjectSettings::new(root.clone())).unwrap();
    let program = TypeChecker::check(&project).unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(program.foreign_libraries.len(), 1);
    assert_eq!(
        program.foreign_libraries[0].name.as_deref(),
        Some("libc.so.6")
    );
    assert_eq!(program.foreign_functions.len(), 1);
    assert_eq!(program.foreign_functions[0].name, "abs");
    assert_eq!(
        program.foreign_functions[0].parameters,
        [CData::Scalar(CType::Int32)]
    );
    assert_eq!(
        program.foreign_functions[0].result,
        Some(CData::Scalar(CType::Int32))
    );
}

#[test]
fn a_library_and_its_functions_are_values_a_program_stores_passes_and_calls() {
    let source = format!(
        "{DECLARED}\
         from typing import Callable\n\
         def through(library: ctypes.CDLL, value: int) -> int:\n    return library.abs(value)\n\
         def apply(function: Callable[[int], int], value: int) -> int:\n    return function(value)\n\
         held = [libc, libc]\n\
         absolute = libc.abs\n\
         shown: Callable[[bool], int] = libc.abs\n\
         print(held[0].abs(-1), through(libc, -2), apply(libc.abs, -3), absolute(-4), shown(True))\n\
         print(libc._name, libc is held[1], held[0].puts(b'x'))\n"
    );
    assert_eq!(crate::common::app(&source), Vec::<String>::new());
    let tree = crate::common::dump(&source);
    assert!(tree.contains("ForeignLibrary libc.so.6"), "{tree}");
    assert!(tree.contains("CData LibraryName"), "{tree}");
    // A call through a value that is no variable evaluates the value first.
    assert!(tree.contains("Sequence"), "{tree}");
    assert!(tree.contains("ForeignCall abs"), "{tree}");
}

#[test]
fn a_callback_is_a_function_pointer_c_calls_and_the_program_calls_through() {
    let source = format!(
        "{DECLARED}\
         Compare = ctypes.CFUNCTYPE(c_int, ctypes.POINTER(c_int), ctypes.POINTER(c_int))\n\
         Unary = ctypes.CFUNCTYPE(c_int, c_int)\n\
         libc.qsort.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t, Compare]\n\
         libc.qsort.restype = None\n\
         class Table(ctypes.Structure):\n    _fields_ = [('apply', Unary)]\n\
         def double(value: int) -> int:\n    return 2 * value\n\
         def call(function: Unary) -> int:\n    return function(3)\n\
         values = (c_int * 2)(2, 1)\n\
         libc.qsort(values, 2, 4, Compare(lambda a, b: a[0] - b[0]))\n\
         table = Table()\n\
         table.apply = Unary(double)\n\
         print(call(Unary(abs)), table.apply(4), Unary()(1) if False else 0)\n"
    );
    assert_eq!(crate::common::app(&source), Vec::<String>::new());
    let root = Utf8PathBuf::from_path_buf(tempfile_root()).unwrap();
    std::fs::write(root.join("app.py"), &source).unwrap();
    let project = Project::load(&root.join("app.py"), ProjectSettings::new(root.clone())).unwrap();
    let program = TypeChecker::check(&project).unwrap();
    let _ = std::fs::remove_dir_all(&root);
    let names: Vec<&str> = program
        .foreign_callbacks
        .iter()
        .map(|callback| callback.name.as_str())
        .collect();
    assert_eq!(names, ["<lambda>", "double", "abs"]);
    let unary = typy_check::Prototype {
        result: Some(CData::Scalar(CType::Int32)),
        parameters: vec![CData::Scalar(CType::Int32)],
    };
    assert_eq!(program.foreign_callbacks[1].prototype, unary);
    // Each call through a function pointer of one prototype is one indirect function.
    let indirect: Vec<_> = program
        .foreign_functions
        .iter()
        .filter(|function| function.indirect)
        .collect();
    assert_eq!(indirect.len(), 1);
    assert_eq!(indirect[0].parameters, unary.parameters);
}

#[test]
fn a_callback_keeps_its_hidden_function_when_the_module_body_is_looked_at_first() {
    // A function whose parameters name a module-level alias makes the checker look at the
    // module body first, then check it again; the callbacks of the look are made again.
    let source = format!(
        "{DECLARED}\
         IntPointer = ctypes.POINTER(c_int)\n\
         Compare = ctypes.CFUNCTYPE(c_int, IntPointer, IntPointer)\n\
         def ascending(a: IntPointer, b: IntPointer) -> int:\n    return a[0] - b[0]\n\
         first = Compare(ascending)\n\
         second = Compare(lambda a, b: b[0] - a[0])\n"
    );
    let root = Utf8PathBuf::from_path_buf(tempfile_root()).unwrap();
    std::fs::write(root.join("app.py"), &source).unwrap();
    let project = Project::load(&root.join("app.py"), ProjectSettings::new(root.clone())).unwrap();
    let program = TypeChecker::check(&project).unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(program.foreign_callbacks.len(), 2);
    for callback in &program.foreign_callbacks {
        assert_eq!(program.function(callback.function).name, "<callback>");
    }
}

#[test]
fn a_pointer_parameter_is_declared_by_pointer_or_by_a_name_bound_to_one() {
    let root = Utf8PathBuf::from_path_buf(tempfile_root()).unwrap();
    let source = "IntPointer = ctypes.POINTER(c_int)\n\
                  libc.frexp.argtypes = [ctypes.c_double, IntPointer]\n\
                  libc.frexp.restype = ctypes.c_double\n\
                  libc.__errno_location.argtypes = []\n\
                  libc.__errno_location.restype = ctypes.POINTER(ctypes.c_int32)\n\
                  e = c_int()\n\
                  print(libc.frexp(2.0, ctypes.byref(e)), libc.frexp(2.0, e), libc.frexp(1.0, None))\n\
                  print(libc.__errno_location()[0])\n";
    std::fs::write(root.join("app.py"), format!("{DECLARED}{source}")).unwrap();
    let project = Project::load(&root.join("app.py"), ProjectSettings::new(root.clone())).unwrap();
    let program = TypeChecker::check(&project).unwrap();
    let _ = std::fs::remove_dir_all(&root);
    let pointer = CData::Pointer(Box::new(CData::Scalar(CType::Int32)));
    assert_eq!(
        program.foreign_functions[0].parameters,
        [CData::Scalar(CType::Double), pointer.clone()]
    );
    assert_eq!(program.foreign_functions[1].result, Some(pointer));
}

#[test]
fn each_call_ctypes_would_refuse_is_an_error_where_it_is_compiled() {
    for (source, message) in [
        (
            "libc.abs(x=1)\n",
            "E0404 `libc.abs` is a C function, which takes positional arguments only",
        ),
        (
            "libc.abs(1, 2)\n",
            "E0404 `libc.abs` takes 1 argument, as its `argtypes` declare, and 2 were given",
        ),
        (
            "libc.puts()\n",
            "E0404 `libc.puts` takes 1 argument, as its `argtypes` declare, and 0 were given",
        ),
        (
            "libc.abs(1.5)\n",
            "E0404 argument 1 of `libc.abs` is a float, where its `argtypes` take an `int`",
        ),
        (
            "libc.puts('text')\n",
            "E0404 argument 1 of `libc.puts` is a str, where its `argtypes` take `bytes` or `None`",
        ),
        (
            "libc.strlen(b'x')\n",
            "E0430 `libc.strlen` is called without both its `argtypes` and its `restype`",
        ),
        (
            "print(libc._handle)\n",
            "E0201 `_handle` of a library is planned for TyPy 1.0 (FFI-16)",
        ),
        (
            "reader = libc.strlen\n",
            "E0430 `libc.strlen` is read without both its `argtypes` and its `restype`",
        ),
        (
            "print(libc.abs.argtypes)\n",
            "E0201 `argtypes` of a C function read as a value is planned for TyPy 1.0 (FFI-16)",
        ),
        (
            "def declare() -> None:\n    libc.abs.restype = ctypes.c_long\n",
            "E0430 `restype` of a C function is declared at module level",
        ),
        (
            "def read(library: ctypes.CDLL) -> None:\n    print(library.abs)\n",
            "E0201 `abs` read as a value through a `ctypes.CDLL` value is planned for TyPy 1.0 (FFI-16)",
        ),
        (
            "def call(library: ctypes.CDLL) -> None:\n    library.strlen(b'x')\n",
            "E0430 `strlen` is called through a `ctypes.CDLL` value, and the library `libc` of module",
        ),
        (
            "libm = ctypes.CDLL('libm.so.6')\nlibm.abs.argtypes = [ctypes.c_long]\n\
             libm.abs.restype = ctypes.c_long\n\
             def call(library: ctypes.CDLL) -> int:\n    return library.abs(1)\n",
            "E0201 `abs` called through a `ctypes.CDLL` value that libraries declare differently is planned for TyPy 1.0 (FFI-16)",
        ),
        (
            "def call(library: ctypes.CDLL) -> None:\n    library.abs(1, 2)\n",
            "E0404 `abs` takes 1 argument, as its `argtypes` declare, and 2 were given",
        ),
        (
            "libc.memset.argtypes = [ctypes.c_void_p, c_int, ctypes.c_size_t]\n\
             libc.memset.restype = ctypes.c_void_p\nfill = libc.memset\n",
            "E0203 `memset` takes arguments of more than one type, so as a value it needs the `Callable` type its context expects",
        ),
        (
            "from typing import Callable\nshown: Callable[[int], str] = libc.abs\n",
            "E0404 `libc.abs` called with an int gives an int, and this `Callable` returns str",
        ),
        (
            "from typing import Callable\nshown: Callable[[str], int] = libc.abs\n",
            "E0404 argument 1 of `libc.abs` is a str, where its `argtypes` take an `int`",
        ),
        (
            "ctypes.memmove(None, None, 0)\n",
            "E0201 `ctypes.memmove` is planned for TyPy 1.0 (FFI-16)",
        ),
        (
            "x = ctypes.pythonapi\n",
            "E0202 `ctypes.pythonapi` reaches CPython's C API, which a TyPy program does not have",
        ),
        (
            "def load() -> None:\n    other = ctypes.CDLL(\"libm.so.6\")\n",
            "E0430 a library is declared at module level and bound to a name",
        ),
    ] {
        let found = refused(source);
        assert!(
            found.iter().any(|each| each.starts_with(message)),
            "{source}: {found:?}"
        );
    }
}

#[test]
fn a_local_name_hides_a_library_of_the_same_name() {
    let found = refused("def f(libc: int) -> int:\n    return libc.abs(1)\n");
    assert!(
        found.iter().any(|each| each.starts_with("E0412")),
        "{found:?}"
    );
    assert_eq!(
        refused("def f() -> int:\n    return libc.abs(-1)\n"),
        Vec::<String>::new()
    );
}

#[test]
fn a_c_bool_argument_takes_any_value_with_a_truth() {
    let source = "libc.isdigit.argtypes = [ctypes.c_bool]\nlibc.isdigit.restype = ctypes.c_bool\nprint(libc.isdigit([1]), libc.isdigit(None), libc.isdigit('x'))\n";
    assert_eq!(refused(source), Vec::<String>::new());
}

#[test]
fn the_typed_dump_shows_a_library_and_a_c_call() {
    let root = Utf8PathBuf::from_path_buf(tempfile_root()).unwrap();
    std::fs::write(
        root.join("app.py"),
        format!("{DECLARED}print(libc.abs(-3))\n"),
    )
    .unwrap();
    let project = Project::load(&root.join("app.py"), ProjectSettings::new(root.clone())).unwrap();
    let program = TypeChecker::check(&project).unwrap();
    let dump = typy_check::dump(&program, &project);
    let _ = std::fs::remove_dir_all(&root);
    for node in ["ForeignLibrary libc.so.6", "ForeignCall abs: int"] {
        assert!(dump.contains(node), "{node} missing from\n{dump}");
    }
}

#[test]
#[allow(clippy::too_many_lines, reason = "one row per refused use")]
fn each_use_of_a_ctypes_object_ctypes_would_refuse_is_an_error_where_it_is_compiled() {
    for (source, message) in [
        (
            "ctypes.c_int(1.5)\n",
            "E0404 the value of `c_int` is a float, where it takes an `int`",
        ),
        (
            "ctypes.c_int(1, 2)\n",
            "E0404 `c_int` takes 0 or 1 positional arguments, and 2 are given",
        ),
        (
            "ctypes.c_int(value=1)\n",
            "E0404 `c_int` takes positional arguments only",
        ),
        (
            "ctypes.c_void_p(b'x')\n",
            "E0404 the value of `c_void_p` is a bytes, where it takes an `int` or `None`",
        ),
        (
            "(ctypes.c_double * 2)(1, 'x')\n",
            "E0404 an item of `c_double_Array_2` is a str, where it takes an `int` or a `float`",
        ),
        (
            "x = c_int(1)\nx.value = 'a'\n",
            "E0402 the value of `c_int` is assigned a str, where it takes an `int`",
        ),
        (
            "a = (c_int * 2)()\na[0] = 1.5\n",
            "E0402 an item of `c_int_Array_2` is assigned a float, where it takes an `int`",
        ),
        (
            "x = c_int(1)\nx.value += 0.5\n",
            "E0402 the value of `c_int` is assigned a float, where it takes an `int`",
        ),
        (
            "x = c_int(1)\nprint(x.contents)\n",
            "E0412 a `c_int` has no attribute `contents` in TyPy",
        ),
        (
            "x = c_int(1)\nprint(x[0])\n",
            "E0401 a `c_int` cannot be indexed",
        ),
        (
            "x = c_int(1)\nx[0] = 1\n",
            "E0401 a `c_int` cannot be indexed",
        ),
        (
            "p = ctypes.pointer(c_int(1))\nprint(p.value)\n",
            "E0412 a `LP_c_int` has no attribute `value` in TyPy",
        ),
        (
            "p = ctypes.pointer(c_int(1))\np.size = 1\n",
            "E0412 a `LP_c_int` has no attribute `size` in TyPy",
        ),
        (
            "p = ctypes.pointer(c_int(1))\np.contents = 5\n",
            "E0402 the `contents` of `LP_c_int` takes a `ctypes` object, and this is an int",
        ),
        (
            "x = c_int(1)\nprint(x[0:1])\n",
            "E0401 a `c_int` cannot be sliced",
        ),
        (
            "a = (c_int * 2)()\na[0:1] = [1]\n",
            "E0201 assigning a slice of a `ctypes` array is planned for TyPy 1.0 (FFI-16)",
        ),
        (
            "A = c_int * 'two'\n",
            "E0404 the length of an array must be an int, and this is a str",
        ),
        (
            "ctypes.byref(5)\n",
            "E0404 `ctypes.byref` takes a `ctypes` object, and an int is given",
        ),
        (
            "ctypes.byref(c_int(1), offset=2)\n",
            "E0404 `ctypes.byref` takes an object and an offset, by position only",
        ),
        (
            "ctypes.sizeof(ctypes.byref(c_int(1)))\n",
            "E0404 `ctypes.sizeof` takes a `ctypes` class or object, and a CArgObject has no size",
        ),
        (
            "ctypes.cast(c_int(1), ctypes.c_void_p)\n",
            "E0404 `ctypes.cast` takes a pointer, an array, a `c_void_p`",
        ),
        (
            "ctypes.cast(None, c_int)\n",
            "E0404 `ctypes.cast` casts to a pointer class, `c_void_p`, `c_char_p` or `c_wchar_p`",
        ),
        (
            "ctypes.cast(None, typ=ctypes.c_void_p, obj=None)\n",
            "E0404 `ctypes.cast` is given `obj` twice",
        ),
        (
            "ctypes.cast(None)\n",
            "E0404 `ctypes.cast` needs its argument `typ`",
        ),
        (
            "ctypes.cast(None, ctypes.c_void_p, 1)\n",
            "E0404 `ctypes.cast` takes at most 2 arguments, and 3 are given",
        ),
        (
            "ctypes.cast(None, ctypes.c_void_p, kind=1)\n",
            "E0404 `ctypes.cast` has no parameter `kind`",
        ),
        (
            "ctypes.addressof(5)\n",
            "E0404 `ctypes.addressof` takes a `ctypes` object, and an int is given",
        ),
        (
            "ctypes.addressof()\n",
            "E0404 `ctypes.addressof` takes one object, by position",
        ),
        (
            "ctypes.create_string_buffer('text')\n",
            "E0404 `ctypes.create_string_buffer` takes `bytes` or an `int`, and a str is given",
        ),
        (
            "ctypes.create_string_buffer(b'x', 'two')\n",
            "E0404 the `size` of `ctypes.create_string_buffer` is an `int` or `None`, and a str",
        ),
        (
            "ctypes.sizeof(5)\n",
            "E0404 `ctypes.sizeof` takes a `ctypes` class or object, and an int has no size",
        ),
        (
            "ctypes.pointer(5)\n",
            "E0404 `ctypes.pointer` takes a `ctypes` object, and an int is given",
        ),
        (
            "ctypes.POINTER(5)\n",
            "E0404 `ctypes.POINTER` takes a `ctypes` class, and an int is given",
        ),
        (
            "ctypes.pointer()\n",
            "E0404 `ctypes.pointer` takes 1 positional argument, and 0 are given",
        ),
        (
            "ctypes.POINTER(c_int)(ctypes.c_long(1))\n",
            "E0404 `LP_c_int` takes a `c_int`, and a c_long is given",
        ),
        (
            "ctypes.POINTER(c_int)(1, 2)\n",
            "E0404 `LP_c_int` takes 0 or 1 positional arguments, and 2 are given",
        ),
        (
            "x = ctypes.c_char(1.5)\n",
            "E0404 the value of `c_char` is a float",
        ),
        (
            "x = ctypes.CFUNCTYPE(None, use_errno=True)\n",
            "E0201 `use_errno` of `ctypes.CFUNCTYPE` is planned for TyPy 1.0 (FFI-16)",
        ),
        (
            "x = ctypes.CFUNCTYPE()\n",
            "E0404 `ctypes.CFUNCTYPE` takes the result's type, or `None`, then each parameter's type",
        ),
        (
            "x = ctypes.CFUNCTYPE(None, c_int * 2)\n",
            "E0404 a prototype of `ctypes.CFUNCTYPE` takes `ctypes` classes other than arrays",
        ),
        (
            "Unary = ctypes.CFUNCTYPE(c_int, c_int)\ndef outer() -> None:\n    scale = 2\n    \
             Unary(lambda value: value * scale)\n",
            "E0201 a callback of a function that captures variables, a bound method or a function value is planned for TyPy 1.0 (FFI-16)",
        ),
        (
            "Unary = ctypes.CFUNCTYPE(c_int, c_int)\nhandler = abs\nUnary(handler)\n",
            "E0201 a callback of a function that captures variables",
        ),
        (
            "Unary = ctypes.CFUNCTYPE(c_int, c_int)\nUnary([abs][0])\n",
            "E0201 a callback of a function that captures variables",
        ),
        (
            "Unary = ctypes.CFUNCTYPE(c_int, c_int)\nUnary(lambda a, b: a)\n",
            "E0404 this `lambda` takes 2 parameters, and the prototype passes 1 arguments by position",
        ),
        (
            "Unary = ctypes.CFUNCTYPE(c_int, c_int)\nUnary(1, 2)\n",
            "E0404 `CFunctionType` takes 0 or 1 positional arguments, and 2 are given",
        ),
        (
            "Words = ctypes.CFUNCTYPE(ctypes.c_char_p, c_int)\nWords(lambda value: b'x')\n",
            "E0201 a callback that takes a structure, or returns a structure, a pointer, a string or a character, is planned for TyPy 1.0 (FFI-16)",
        ),
        (
            "Unary = ctypes.CFUNCTYPE(c_int, c_int)\nUnary(abs)(1, 2)\n",
            "E0404 this `CFunctionType` takes 1 argument, as its prototype declares, and 2 were given",
        ),
        (
            "Unary = ctypes.CFUNCTYPE(c_int, c_int)\nUnary(abs)(value=1)\n",
            "E0404 a `CFunctionType` is a C function, which takes positional arguments only",
        ),
        (
            "Unary = ctypes.CFUNCTYPE(c_int, c_int)\nUnary(abs)('x')\n",
            "E0404 argument 1 of `CFunctionType` is a str, where its `argtypes` take an `int`",
        ),
        (
            "Unary = ctypes.CFUNCTYPE(c_int, c_int)\nlibc.abs(Unary(abs))\n",
            "E0404 argument 1 of `libc.abs` is a CFunctionType, where its `argtypes` take an `int`",
        ),
        (
            "x = ctypes.Structure\n",
            "E0201 `ctypes.Structure` other than as the one base of a class at module level",
        ),
        ("s = {c_int(1)}\n", "E0413"),
        ("if c_int:\n    pass\n", "E0304"),
        (
            "ctypes.sizeof(x=c_int)\n",
            "E0404 `ctypes.sizeof` takes 1 positional argument, and 1 is given",
        ),
        ("ctypes.sizeof(missing)\n", "E0205"),
        ("ctypes.POINTER(c_int)(missing)\n", "E0205"),
        ("c_int(missing)\n", "E0205"),
        ("A = c_int * missing\n", "E0205"),
        (
            "from typing import Iterable\n\
             def f(values: Iterable[int]) -> None:\n    flag = ctypes.c_bool()\n    \
             flag.value = values\n",
            "E0304 the value of `c_bool` is assigned an Iterable[int], whose truth cannot be tested",
        ),
        ("x = (1 * 2)(3)\n", "E0401 an int cannot be called"),
    ] {
        let found = refused(source);
        assert!(
            found.iter().any(|each| each.starts_with(message)),
            "{source}: {found:?}"
        );
    }
}

#[test]
fn a_c_function_takes_an_object_by_reference_as_ctypes_does() {
    let declared = "libc.frexp.argtypes = [ctypes.c_double, ctypes.POINTER(c_int)]\n\
                    libc.frexp.restype = ctypes.c_double\n\
                    libc.memset.argtypes = [ctypes.c_void_p, c_int, ctypes.c_size_t]\n\
                    libc.memset.restype = None\n";
    assert_eq!(
        refused(&format!(
            "{declared}e = c_int()\na = (c_int * 2)()\n\
             libc.frexp(1.0, e)\nlibc.frexp(1.0, ctypes.byref(e))\nlibc.frexp(1.0, a)\n\
             libc.frexp(1.0, ctypes.pointer(e))\nlibc.frexp(1.0, None)\n\
             libc.memset(a, 0, 8)\nlibc.memset(ctypes.byref(e), 0, 4)\n\
             libc.memset(ctypes.pointer(e), 0, 4)\nlibc.memset(None, 0, 0)\n\
             import math\nlibc.abs(math.floor(2.5))\nlibc.abs(len(b'ab'))\n"
        )),
        Vec::<String>::new()
    );
    for (source, message) in [
        (
            "libc.frexp(1.0, ctypes.c_long(1))\n",
            "E0404 argument 2 of `libc.frexp` is a c_long, where its `argtypes` take a pointer to `c_int`",
        ),
        (
            "libc.frexp(1.0, 5)\n",
            "E0404 argument 2 of `libc.frexp` is an int, where its `argtypes` take a pointer",
        ),
        (
            "libc.frexp(1.0, ctypes.byref(ctypes.c_long(1)))\n",
            "E0404 argument 2 of `libc.frexp` is `byref` of a c_long, where",
        ),
        (
            "libc.memset(c_int(1), 0, 4)\n",
            "E0404 argument 1 of `libc.memset` is a c_int, where its `argtypes` take an `int`, \
             `bytes`, `None`, a pointer, an array or `byref` of an object",
        ),
        (
            "libc.abs(ctypes.byref(c_int(1)))\n",
            "E0404 argument 1 of `libc.abs` is `byref` of a c_int, where its `argtypes` take",
        ),
        (
            "libc.frexp(1.0, ctypes.byref(ctypes.pointer(c_int(1))))\n",
            "E0404 argument 2 of `libc.frexp` is `byref` of a LP_c_int, where",
        ),
        (
            "libc.abs(ctypes.byref(5))\n",
            "E0404 `ctypes.byref` takes a `ctypes` object, and an int is given",
        ),
        (
            "libc.abs(ctypes.byref())\n",
            "E0404 `ctypes.byref` takes an object and an offset, by position only",
        ),
        (
            "kept = ctypes.byref(ctypes.c_long(1))\nlibc.frexp(1.0, kept)\n",
            "E0404 argument 2 of `libc.frexp` is `byref` of a c_long, where",
        ),
        (
            "def f() -> int:\n    byref = c_int\n    return libc.abs(byref(5))\n",
            "E0404 argument 1 of `libc.abs` is a c_int, where its `argtypes` take an `int`",
        ),
    ] {
        let found = refused(&format!("{declared}{source}"));
        assert!(
            found.iter().any(|each| each.starts_with(message)),
            "{source}: {found:?}"
        );
    }
}

#[test]
fn a_ctypes_object_is_made_read_and_written_as_ctypes_does() {
    let source = "x = c_int(5)\nx.value = True\nx.value += 1\n\
                  b = ctypes.c_bool([1])\nb.value = 'text'\n\
                  d = ctypes.c_double(1)\nd.value = 2\n\
                  s = ctypes.c_char_p()\ns.value = b'x'\ns.value = None\n\
                  v = ctypes.c_void_p(16)\nv.value = None\nv.value = True\n\
                  A = c_int * 3\na = A(1, 2)\na[2] = a[0] + len(a)\n\
                  p = ctypes.pointer(x)\np[0] = 3\np.contents.value = 4\nq = ctypes.POINTER(c_int)()\n\
                  r = ctypes.POINTER(c_int)(x)\n\
                  print(x, x.value, b.value, d.value, s.value, v.value, ctypes.sizeof(a), ctypes.sizeof(A))\n\
                  print(bool(q), x == x, x is x, [i for i in a], 2 in a, list(reversed(a)), r[0])\n\
                  def f() -> int:\n    return A(7)[0] + ctypes.sizeof(c_int)\n";
    assert_eq!(refused(source), Vec::<String>::new());
}

const SHAPES: &str = "\
class Point(ctypes.Structure):
    _fields_ = [(\"x\", c_int), (\"y\", ctypes.c_double)]


class Box(ctypes.Structure):
    _fields_ = [(\"corner\", Point), (\"cells\", c_int * 2), (\"next\", ctypes.POINTER(Point))]


libc.div.argtypes = [c_int, c_int]
libc.div.restype = Point
libc.labs.argtypes = [Point]
libc.labs.restype = c_int
";

#[test]
fn a_structure_is_made_read_written_and_passed_as_ctypes_does() {
    let source = format!(
        "{SHAPES}p = Point(1, y=2.5)\nb = Box(p, next=ctypes.pointer(p))\n\
         b.corner.x += 1\nb.corner = Point()\nb.cells[0] = b.corner.x\nb.next = None\n\
         points = (Point * 2)(p)\npoints[1] = p\nq = ctypes.POINTER(Point)(p)\n\
         print(p.x, p.y, b.corner.y, b.cells[1], bool(b.next), points[0].x, q.contents.x, q[0].y)\n\
         print(ctypes.sizeof(Box), [each.x for each in points], libc.div(7, 2).x, libc.labs(p))\n\
         def f() -> int:\n    return Point(3).x + Box().corner.x\n"
    );
    assert_eq!(refused(&source), Vec::<String>::new());
}

#[test]
fn each_use_of_a_structure_ctypes_would_refuse_is_an_error_where_it_is_compiled() {
    for (source, message) in [
        (
            "Point(1, 2.0, 3)\n",
            "E0404 `Point` has 2 fields, and 3 positional arguments are given",
        ),
        ("Point(z=1)\n", "E0404 `Point` has no field `z`"),
        (
            "class One(ctypes.Structure):\n    _fields_ = [(\"x\", c_int)]\nOne(1, 2)\n",
            "E0404 `One` has 1 field, and 2 positional arguments are given",
        ),
        (
            "Point(1, x=2)\n",
            "E0404 the field `x` of `Point` is given twice",
        ),
        (
            "Point(1.5)\n",
            "E0404 the field `x` of `Point` is a float, where it takes an `int`",
        ),
        (
            "Box(Box())\n",
            "E0404 the field `corner` of `Box` is a Box, where it takes a `Point`",
        ),
        (
            "Box(next=Point())\n",
            "E0404 the field `next` of `Box` is a Point, where it takes a `LP_Point` or `None`",
        ),
        ("print(Point().z)\n", "E0412 `Point` has no field `z`"),
        (
            "p = Point()\np.z = 1\n",
            "E0201 assigning `z` of a `Point` object, which is no field, is planned for TyPy 2.0",
        ),
        (
            "b = Box()\nb.corner = 5\n",
            "E0402 the field `corner` of `Box` is assigned an int, where it takes a `Point`",
        ),
        ("print(Point()[0])\n", "E0401 a `Point` cannot be indexed"),
        (
            "class S(ctypes.Structure, Point):\n    pass\n",
            "E0201 a `Structure` or `Union` subclass with several bases is planned for TyPy 2.0",
        ),
        (
            "x = ctypes.Union\n",
            "E0201 `ctypes.Union` other than as the one base of a class at module level is \
             planned for TyPy 1.0 (FFI-16)",
        ),
        (
            "libc.labs(Box())\n",
            "E0404 argument 1 of `libc.labs` is a Box, where its `argtypes` take a `Point`",
        ),
        (
            "libc.labs(ctypes.byref(Point()))\n",
            "E0404 argument 1 of `libc.labs` is `byref` of a Point, where",
        ),
        ("print(Point.x)\n", "E0412"),
    ] {
        let found = refused(&format!("{SHAPES}{source}"));
        assert!(
            found.iter().any(|each| each.starts_with(message)),
            "{source}: {found:?}"
        );
    }
}

#[test]
fn a_structure_class_is_called_and_named_through_the_module_that_declares_it() {
    let root = Utf8PathBuf::from_path_buf(tempfile_root()).unwrap();
    std::fs::write(
        root.join("shapes.py"),
        "import ctypes\n\nclass Point(ctypes.Structure):\n    _fields_ = [(\"x\", ctypes.c_int)]\n",
    )
    .unwrap();
    std::fs::write(
        root.join("app.py"),
        "import ctypes\nimport shapes\nfrom shapes import Point\n\n\
         class Segment(ctypes.Structure):\n    _fields_ = [(\"start\", Point), (\"end\", shapes.Point)]\n\n\
         segment = Segment(shapes.Point(1), end=Point(2))\n\
         print(segment.start.x + segment.end.x, shapes.Point(3).x)\n\
         print(shapes.Point(4, 5))\n",
    )
    .unwrap();
    let project = Project::load(&root.join("app.py"), ProjectSettings::new(root.clone())).unwrap();
    let found: Vec<String> = match TypeChecker::check(&project) {
        Ok(_) => Vec::new(),
        Err(diagnostics) => diagnostics
            .iter()
            .map(|diagnostic| format!("{} {}", diagnostic.code(), diagnostic.message()))
            .collect(),
    };
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(
        found,
        ["E0404 `Point` has 1 field, and 2 positional arguments are given"]
    );
}

#[test]
fn structures_of_two_other_modules_are_each_found_in_their_own_module() {
    let points = "import ctypes\n\n\nclass Point(ctypes.Structure):\n    \
                  _fields_ = [(\"x\", ctypes.c_int)]\n";
    let sizes = "import ctypes\n\n\nclass Size(ctypes.Structure):\n    \
                 _fields_ = [(\"width\", ctypes.c_int), (\"height\", ctypes.c_int)]\n";
    let app = "import ctypes\nfrom points import Point\nfrom sizes import Size\n\n\n\
               class Frame(ctypes.Structure):\n    \
               _fields_ = [(\"corner\", Point), (\"size\", Size)]\n\n\n\
               frame = Frame(Point(1), Size(2, 3))\n\
               print(frame.corner.x + frame.size.width * frame.size.height)\n";
    assert_eq!(
        crate::common::codes(&[("app.py", app), ("points.py", points), ("sizes.py", sizes)]),
        Vec::<String>::new()
    );
}

#[test]
fn ffi_11_members_layout_attributes_and_casts_a_program_may_use_are_accepted() {
    let source = "from typing import ClassVar\nimport typing\n\n\n\
                  class Base(ctypes.Structure):\n    _fields_ = [(\"x\", c_int)]\n    \
                  limit: ClassVar[int] = 3\n    other: typing.ClassVar[int] = 4\n    \
                  values: list[int] = [1]\n\n    \
                  def __init__(self, x: int) -> None:\n        super().__init__(x)\n\n    \
                  def __doubled(self) -> int:\n        return self.x * 2\n\n    \
                  @classmethod\n    def make(cls) -> \"Base\":\n        return cls(1)\n\n\n\
                  class Derived(Base):\n    pass\n\n\n\
                  made = Derived.make()\n\
                  print(made.x, Base.limit + Base.other, Base.values)\n\n\n\
                  class Gcc(ctypes.Structure):\n    _layout_ = \"gcc-sysv\"\n    \
                  _fields_ = [(\"a\", c_int)]\n\n\n\
                  class Unlaid(ctypes.Structure):\n    _layout_ = \"gcc-sysv\"\n    _pack_ = 1\n\n\n\
                  class Packed(ctypes.Union):\n    _pack_ = 1\n    _fields_ = [(\"a\", c_int)]\n\n\n\
                  class Plain:\n    _fields_ = 1\n\n\n\
                  Plain._fields_ = 2\n\
                  n = 2\n\
                  Pointed = ctypes.POINTER(c_int * n)\n\
                  maybe = ctypes.pointer(c_int(1)) if n else None\n\
                  print(ctypes.cast(maybe, ctypes.c_void_p).value is not None, Pointed)\n";
    assert_eq!(refused(source), Vec::<String>::new());
}

#[test]
fn ffi_11_each_use_of_a_structure_member_ctypes_would_refuse_is_an_error() {
    let members = "class Shape(ctypes.Structure):\n    _fields_ = [(\"x\", c_int)]\n    \
                   count: int = 0\n\n    \
                   def area(self) -> int:\n        return 1\n\n    \
                   @property\n    def value(self) -> int:\n        return self.x\n\n    \
                   @value.setter\n    def value(self, given: int) -> None:\n        \
                   self.x = given\n\n\n\
                   class Named(ctypes.Structure):\n    _fields_ = [(\"name\", ctypes.c_char * 3)]\n\n\n\
                   shape = Shape()\n";
    for (source, message) in [
        ("shape.x()\n", "E04"),
        ("shape.nothing()\n", "E04"),
        (
            "shape.value = 'x'\n",
            "E0402 the property `Shape.value` takes an int",
        ),
        ("shape.value = missing\n", "E0205"),
        (
            "Shape.area = 5\n",
            "E0201 assigning `area` of the structure class `Shape`",
        ),
        (
            "Shape.count = 'x'\n",
            "E0402 `Shape.count` was declared as int",
        ),
        ("Shape.count = missing\n", "E0205"),
        ("Named(5)\n", "E0404 the field `name` of `Named` is an int"),
        ("Named(missing)\n", "E0205"),
        ("print((c_int * 2)().value)\n", "E0412"),
        ("ctypes.pointer(c_int(1)).contents = missing\n", "E0205"),
        ("numbers = (c_int * 2)()\nnumbers.value = 5\n", "E0412"),
        (
            "text = ctypes.create_string_buffer(2)\ntext.value = 5\n",
            "E0402 the `value` of `c_char_Array` takes a bytes",
        ),
        (
            "text = ctypes.create_string_buffer(2)\ntext.value = missing\n",
            "E0205",
        ),
        ("print((ctypes.c_wchar * 2)().raw)\n", "E0412"),
        (
            "class Other(Shape):\n    def size(self) -> int:\n        return super().width()\n",
            "E0201 `super().width` in a method of a structure class",
        ),
        (
            "class Wrong(ctypes.Structure):\n    @value.setter\n    def size(self, v: int) -> None:\n        pass\n",
            "E0201 a decorator other than",
        ),
        (
            "class Twice(ctypes.Structure):\n    a = b = 1\n",
            "E0201 a statement other than a `def` or an assignment to one name",
        ),
        ("ctypes.byref(missing)\n", "E0205"),
        ("ctypes.cast(missing, ctypes.c_void_p)\n", "E0205"),
        ("ctypes.cast(None, missing)\n", "E0205"),
        (
            "ctypes.cast(None, c_int * 2)\n",
            "E0404 `ctypes.cast` casts to a pointer class",
        ),
        ("ctypes.create_string_buffer(b'x', missing)\n", "E0205"),
    ] {
        let found = refused(&format!("{members}{source}"));
        assert!(
            found.iter().any(|each| each.starts_with(message)),
            "{source}: {found:?}"
        );
    }
}

#[test]
fn ffi_11_a_structure_of_another_module_is_reached_through_its_names() {
    let shapes = "import ctypes\n\n\nclass Point(ctypes.Structure):\n    \
                  _fields_ = [(\"x\", ctypes.c_int)]\n    UNIT: int = 10\n\n    \
                  def total(self) -> int:\n        return self.x + Point.UNIT\n";
    let app = "import shapes\nfrom shapes import Point\n\n\
               point = Point(1)\nprint(point.total(), Point.UNIT)\n\
               Point.UNIT = 4\nshapes.Point.UNIT = 5\n";
    assert_eq!(
        crate::common::codes(&[("app.py", app), ("shapes.py", shapes)]),
        Vec::<String>::new()
    );
}
