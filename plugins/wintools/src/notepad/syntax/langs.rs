//! What the highlighter knows of each format: a table, no code.
use super::Kind::{self, *};

/// A piece with a beginning and an end: a string or a block comment.
pub(super) struct Span {
    pub(super) open: &'static str,
    pub(super) close: &'static str,
    /// The character that takes the meaning from the next one.
    pub(super) esc: Option<char>,
    /// It may go on in the next line.
    pub(super) lines: bool,
    pub(super) kind: Kind,
}

const fn string(open: &'static str) -> Span {
    Span { open, close: open, esc: Some('\\'), lines: false, kind: Str }
}
/// A string without escapes.
const fn raw(open: &'static str, close: &'static str, lines: bool) -> Span {
    Span { open, close, esc: None, lines, kind: Str }
}
const fn block(open: &'static str, close: &'static str) -> Span {
    Span { open, close, esc: None, lines: true, kind: Comment }
}

/// Formats that are read by their own rules.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Rules {
    Code,
    /// `"key": value`
    Json,
    /// `[section]` and `key = value`
    Ini,
    /// `key: value`
    Yaml,
    Xml,
    Markdown,
    Diff,
}

pub struct Lang {
    pub(super) name: &'static str,
    /// Extensions, and whole names of files that have none, in lower case.
    pub(super) files: &'static str,
    pub(super) rules: Rules,
    /// What begins a comment up to the end of the line. `#` and words count only at the beginning of a word.
    pub(super) line: &'static [&'static str],
    pub(super) spans: &'static [Span],
    pub(super) words: &'static str,
    pub(super) types: &'static str,
    /// Capitals make no difference in its words.
    pub(super) any_case: bool,
}

const C_SPANS: &[Span] = &[block("/*", "*/"), string("\""), string("'")];
const JS_SPANS: &[Span] = &[block("/*", "*/"), string("\""), string("'"), Span { open: "`", close: "`", esc: Some('\\'), lines: true, kind: Str }];
const QUOTES: &[Span] = &[string("\""), string("'")];
const PLAIN: Lang = Lang { name: "", files: "", rules: Rules::Code, line: &[], spans: &[], words: "", types: "", any_case: false };

pub(super) const LANGS: &[Lang] = &[
    Lang { name: "JSON", files: "json jsonc json5 geojson webmanifest ipynb har", rules: Rules::Json, line: &["//"], spans: &[block("/*", "*/"), string("\"")], words: "true false null", ..PLAIN },
    Lang { name: "XML", files: "xml xaml svg xsd xsl xslt csproj vbproj vcxproj props targets config manifest resx rss plist wxs html htm xhtml", rules: Rules::Xml, ..PLAIN },
    Lang { name: "INI", files: "ini inf cfg conf cnf reg url properties env editorconfig gitconfig desktop service", rules: Rules::Ini, line: &[";", "#"], spans: &[string("\"")], ..PLAIN },
    Lang { name: "TOML", files: "toml cargo.lock", rules: Rules::Ini, line: &["#"], spans: &[Span { open: "\"\"\"", close: "\"\"\"", esc: Some('\\'), lines: true, kind: Str }, raw("'''", "'''", true), string("\""), raw("'", "'", false)], words: "true false", ..PLAIN },
    Lang { name: "YAML", files: "yaml yml", rules: Rules::Yaml, line: &["#"], spans: &[string("\""), raw("'", "'", false)], words: "true false null yes no on off", ..PLAIN },
    Lang { name: "Markdown", files: "md markdown mkd", rules: Rules::Markdown, ..PLAIN },
    Lang { name: "Diff", files: "diff patch", rules: Rules::Diff, ..PLAIN },
    // it comes before the shells: there a backtick is the escape
    Lang { name: "PowerShell", files: "ps1 psm1 psd1", line: &["#"], spans: &[block("<#", "#>"), raw("@\"", "\"@", true), raw("@'", "'@", true), Span { open: "\"", close: "\"", esc: Some('`'), lines: true, kind: Str }, raw("'", "'", true)],
        words: "begin break catch class continue data do dynamicparam else elseif end enum exit filter finally for foreach from function hidden if in param process return static switch throw trap try until using while", any_case: true, ..PLAIN },
    Lang { name: "Batch", files: "bat cmd", line: &["::", "rem"], spans: &[raw("\"", "\"", false)],
        words: "assoc call cd chdir choice cls copy del dir do echo else endlocal erase errorlevel exist exit for goto if in md mkdir move not nul pause popd pushd rd ren rename rmdir set setlocal shift start title type ver xcopy robocopy defined equ neq lss leq gtr geq", any_case: true, ..PLAIN },
    Lang { name: "Shell", files: "sh bash zsh bashrc zshrc profile dockerfile makefile mk gitignore", line: &["#"], spans: &[Span { open: "\"", close: "\"", esc: Some('\\'), lines: true, kind: Str }, raw("'", "'", true)],
        words: "if then else elif fi for in do done while until case esac function return break continue exit export local readonly declare set unset shift source eval exec trap alias echo cd test FROM RUN CMD COPY ADD ENV ARG WORKDIR EXPOSE ENTRYPOINT USER VOLUME LABEL ifeq ifneq ifdef endif include", ..PLAIN },
    Lang { name: "Rust", files: "rs", line: &["//"], spans: &[block("/*", "*/"), raw("r##\"", "\"##", true), raw("r#\"", "\"#", true), raw("r\"", "\"", true), Span { open: "\"", close: "\"", esc: Some('\\'), lines: true, kind: Str }],
        words: "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type union unsafe use where while macro_rules",
        types: "bool char f32 f64 i8 i16 i32 i64 i128 isize str u8 u16 u32 u64 u128 usize String Vec Option Result Box Some None Ok Err", ..PLAIN },
    Lang { name: "C", files: "c h cpp cc cxx hpp hxx ino", line: &["//"], spans: C_SPANS,
        words: "alignas alignof auto break case catch class const consteval constexpr const_cast continue co_await co_return co_yield decltype default delete do dynamic_cast else enum explicit export extern false final for friend goto if inline mutable namespace new noexcept nullptr NULL operator override private protected public register reinterpret_cast return sizeof static static_assert static_cast struct switch template this throw true try typedef typeid typename union using virtual volatile while define elif endif ifdef ifndef include pragma undef",
        types: "bool char char16_t char32_t double float int long short signed size_t unsigned void wchar_t int8_t int16_t int32_t int64_t uint8_t uint16_t uint32_t uint64_t", ..PLAIN },
    Lang { name: "C#", files: "cs", line: &["//"], spans: &[block("/*", "*/"), raw("\"\"\"", "\"\"\"", true), raw("@\"", "\"", true), string("\""), string("'")],
        words: "abstract as async await base break case catch checked class const continue default delegate do else enum event explicit extern false finally fixed for foreach get goto if implicit in init interface internal is lock namespace new null operator out override params private protected public readonly record ref required return sealed set sizeof stackalloc static struct switch this throw true try typeof unchecked unsafe using virtual volatile when where while with yield",
        types: "bool byte char decimal double dynamic float int long nint nuint object sbyte short string uint ulong ushort var void", ..PLAIN },
    Lang { name: "Java", files: "java kt kts gradle groovy scala", line: &["//"], spans: &[block("/*", "*/"), raw("\"\"\"", "\"\"\"", true), string("\""), string("'")],
        words: "abstract assert break case catch class companion const continue data default def do else enum extends false final finally for fun if implements import in instanceof interface internal is lateinit native new null object open override package private protected public record return sealed static super suspend switch synchronized this throw throws transient true try typealias val var volatile when while yield",
        types: "boolean byte char double float int long short void String Integer Long Boolean Double Object Int Unit Any", ..PLAIN },
    Lang { name: "JavaScript", files: "js mjs cjs jsx ts tsx mts cts vue", line: &["//"], spans: JS_SPANS,
        words: "abstract as async await break case catch class const continue debugger declare default delete do else enum export extends false finally for from function get if implements import in instanceof interface keyof let namespace new null of private protected public readonly return satisfies set static super switch this throw true try type typeof undefined var void while with yield",
        types: "any bigint boolean never number object string symbol unknown Array Date Error Map Math Object Promise Set JSON", ..PLAIN },
    Lang { name: "Go", files: "go", line: &["//"], spans: &[block("/*", "*/"), raw("`", "`", true), string("\""), string("'")],
        words: "break case chan const continue default defer else fallthrough false for func go goto if import interface iota map nil package range return select struct switch true type var",
        types: "any bool byte complex64 complex128 error float32 float64 int int8 int16 int32 int64 rune string uint uint8 uint16 uint32 uint64 uintptr", ..PLAIN },
    Lang { name: "Python", files: "py pyw pyi", line: &["#"], spans: &[Span { open: "\"\"\"", close: "\"\"\"", esc: Some('\\'), lines: true, kind: Str }, Span { open: "'''", close: "'''", esc: Some('\\'), lines: true, kind: Str }, string("\""), string("'")],
        words: "and as assert async await break case class continue def del elif else except False finally for from global if import in is lambda match None nonlocal not or pass raise return True try while with yield self",
        types: "bool bytes dict float frozenset int list object set str tuple", ..PLAIN },
    Lang { name: "Ruby", files: "rb rake gemfile", line: &["#"], spans: QUOTES,
        words: "alias and begin break case class def do else elsif end ensure false for if in module next nil not or redo require rescue retry return self super then true undef unless until when while yield", ..PLAIN },
    Lang { name: "PHP", files: "php", line: &["//", "#"], spans: C_SPANS,
        words: "abstract and array as break case catch class clone const continue declare default do echo else elseif extends false final finally fn for foreach function global if implements include include_once instanceof interface match namespace new null or print private protected public readonly require require_once return static switch throw trait true try use var while yield",
        types: "bool float int iterable mixed object string void", ..PLAIN },
    Lang { name: "Lua", files: "lua", line: &["--"], spans: &[block("--[[", "]]"), raw("[[", "]]", true), string("\""), string("'")],
        words: "and break do else elseif end false for function goto if in local nil not or repeat return then true until while", ..PLAIN },
    Lang { name: "SQL", files: "sql", line: &["--"], spans: &[block("/*", "*/"), raw("'", "'", true), raw("\"", "\"", false)],
        words: "add all alter and any as asc begin between by cascade case check column commit constraint create cross database default delete desc distinct drop else end escape exec exists foreign from full function grant group having if in index inner insert intersect into is join key left like limit not null offset on or order outer over partition primary procedure references returning revoke right rollback row select set table then to top transaction trigger union unique update using values view when where with",
        types: "bigint binary bit blob boolean char date datetime decimal double float int integer json money nchar numeric nvarchar real serial smallint text time timestamp tinyint uuid varbinary varchar", any_case: true, ..PLAIN },
    Lang { name: "CSS", files: "css scss less", line: &[], spans: C_SPANS,
        words: "important media import supports keyframes font-face charset layer container from to auto none inherit initial unset", ..PLAIN },
];
