//! The line-comment markers the comment actions use when the app sets none.

/// The line-comment marker of the language a grammar names, in any case.
///
/// Covers the names of both backends: `C++` in a `.sublime-syntax`, `cpp` in a
/// tree-sitter grammar. `None` for an unknown language or one without line
/// comments, such as HTML.
pub(crate) fn for_language(name: &str) -> Option<&'static str> {
    Some(match name.to_ascii_lowercase().as_str() {
        "rust" | "c" | "c++" | "cpp" | "c#" | "c_sharp" | "objective-c" | "objective-c++" | "objc" | "d" | "f#"
        | "fsharp" | "go" | "java" | "kotlin" | "scala" | "groovy" | "swift" | "dart" | "zig" | "javascript"
        | "javascript (babel)" | "jsx" | "typescript" | "typescriptreact" | "tsx" | "php" | "php_only" | "scss"
        | "less" | "proto" | "protocol buffers" | "glsl" | "hlsl" | "wgsl" => "//",
        "python" | "ruby" | "perl" | "r" | "julia" | "elixir" | "nix" | "bash" | "shell"
        | "bourne again shell (bash)" | "shell-unix-generic" | "fish" | "powershell" | "yaml" | "toml" | "hcl"
        | "terraform" | "make" | "makefile" | "cmake" | "dockerfile" | "graphql" => "#",
        "sql" | "lua" | "haskell" | "elm" | "ada" => "--",
        "latex" | "tex" | "erlang" | "matlab" => "%",
        "lisp" | "commonlisp" | "scheme" | "racket" => ";",
        "clojure" => ";;",
        _ => return None,
    })
}
