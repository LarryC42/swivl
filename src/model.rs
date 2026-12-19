use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveView {
    Available,
    Running,
    /// Apps the user has tucked away, listed so they can be restored.
    Hidden,
    /// Clutter suggestions, reviewed one by one before hiding.
    Suggested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemKind {
    Executable,
    ScriptCmd,
    ScriptBat,
    ScriptPs1,
    Shortcut,
    ControlPanel,
    WinXLocation,
    Location,
}

impl ItemKind {
    pub fn badge_label(&self) -> Option<&'static str> {
        match self {
            ItemKind::ScriptCmd => Some("CMD"),
            ItemKind::ScriptBat => Some("BAT"),
            ItemKind::ScriptPs1 => Some("PS1"),
            ItemKind::ControlPanel => Some("CPL"),
            ItemKind::WinXLocation => Some("WIN+X"),
            ItemKind::Location => Some("FOLDER"),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub args: Option<String>,
    pub working_dir: Option<PathBuf>,
    pub source: String,
    pub kind: ItemKind,
    pub is_console: bool,
    pub aliases: Vec<String>,
    pub pinned: bool,
    /// What the item is, in words: shortcut comment, version info or a sidecar note.
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub use_count: u32,
    #[serde(default)]
    pub last_used: u64,
}

pub fn source_priority(source: &str) -> u8 {
    match source {
        "Taskbar" => 0,
        "Pinned Start Menu" => 1,
        "Desktop" | "Public Desktop" => 2,
        "Start Menu" | "Windows apps" => 3,
        "Win+X" | "Control Panel" | "Locations" => 4,
        "PATH" => 5,
        _ => 6,
    }
}

pub fn sort_available_entries(entries: &mut [AppEntry]) {
    entries.sort_by(|a, b| {
        b.pinned
            .cmp(&a.pinned)
            .then_with(|| b.last_used.cmp(&a.last_used))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

#[derive(Debug, Clone)]
pub struct RunningEntry {
    pub hwnd: isize,
    #[allow(dead_code)]
    pub pid: u32,
    pub title: String,
    pub custom_name: Option<String>,
    pub exe_path: Option<PathBuf>,
    pub exe_name: String,
    /// Friendly name of the owning program, e.g. "Windows Terminal".
    pub app_name: String,
    pub desktop_index: Option<usize>,
    pub desktop_name: Option<String>,
    pub mru_rank: usize,
}

#[derive(Debug, Clone)]
pub struct VirtualDesktopInfo {
    pub index: usize,
    pub id: String,
    pub name: String,
    pub is_current: bool,
    pub window_count: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsageStats {
    pub count: u32,
    pub last_used: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WindowGeometry {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ItemOverride {
    pub name: Option<String>,
    pub description: Option<String>,
    pub args: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanSources {
    pub taskbar: bool,
    pub pinned_start: bool,
    pub desktop: bool,
    pub start_menu: bool,
    pub winx_cpl: bool,
    pub path: bool,
}

impl Default for ScanSources {
    fn default() -> Self {
        Self {
            taskbar: true,
            pinned_start: true,
            desktop: true,
            start_menu: true,
            winx_cpl: true,
            path: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UserConfig {
    pub aliases: HashMap<String, Vec<String>>,
    pub pinned: Vec<String>,
    pub window_names: HashMap<String, String>,
    #[serde(default)]
    pub usage: HashMap<String, UsageStats>,
    #[serde(default)]
    pub window: Option<WindowGeometry>,
    #[serde(default)]
    pub custom_items: Vec<PathBuf>,
    #[serde(default = "default_true")]
    pub auto_scan: bool,
    #[serde(default)]
    pub scan_sources: ScanSources,
    #[serde(default)]
    pub item_overrides: HashMap<String, ItemOverride>,
    /// Ids of apps kept out of the Apps list.
    #[serde(default)]
    pub hidden: Vec<String>,
    /// Ids the user chose to keep, so they are never suggested for hiding again.
    #[serde(default)]
    pub keep: Vec<String>,
}

/// Command-line programs that need arguments or a console to be useful, so they
/// are not what you launch from a launcher. Matched on the program's file name
/// (lower case) for entries found on PATH. Hidden apps can always be restored.
pub const COMMAND_LINE_TOOLS: &[&str] = &[
    "__nvcc_device_query", "acyclic", "agentservice", "aggregatorhost", "alembic",
    "applicationframehost", "appvclient", "appvnice", "appvshnotify", "arp", "at", "atbroker",
    "attrib", "audiodg", "awk", "backgroundtaskhost", "base32", "base64", "basename", "basenc",
    "bcdboot", "bcdedit", "bcomps", "bitsadmin", "bootsect", "cacls", "calibr-mcp", "cargo",
    "cargo-clippy", "cargo-deny", "cargo-fmt", "cargo-fuzz", "cargo-llvm-cov", "cargo-miri",
    "cat", "ccomps", "certutil", "chcp", "chgusr", "chkdsk", "chkntfs", "choice", "cipher",
    "circo", "cksum", "clawdhub", "clawhub", "clinfo", "clippy-driver", "cloudnotifications",
    "cmdkey", "cmdl32", "cmstp", "comm", "comp", "compact", "compute-sanitizer", "conhost",
    "convert", "corepack", "cp", "credentialuibroker", "cscript", "csplit", "csrss", "csv2rdf",
    "csvw2datasette", "csvw2json", "csvw2markdown", "csvw2sqlite", "csvwdescribe",
    "csvwvalidate", "ctfmon", "cu++filt", "cudafe++", "cuobjdump", "curl", "cut", "dashost",
    "dataexchangehost", "date", "debugpy", "debugpy-adapter", "devicecensus", "df", "dijkstra",
    "dirname", "diskpart", "diskperf", "disksnapshot", "dism", "dllhost",
    "dmnotificationbroker", "dnx", "dot", "dot2gxl", "dot_builtins", "dotenv", "dotnet",
    "driverquery", "dsregcmd", "dtexec", "dtsinstall", "dtutil", "du", "dwm", "dxdiag", "echo",
    "edgepaint", "env", "expand", "expr", "extrac32", "f2py", "factor", "false", "fatbinary",
    "fc", "fd", "fdp", "ffmpeg", "ffplay", "ffprobe", "find", "findstr", "flask", "fmt", "fold",
    "fontdrvhost", "fonttools", "forfiles", "format", "fsutil", "ftp", "gawk", "gawk-3.1.6",
    "getmac", "gh", "git", "git-lfs", "git-receive-pack", "git-upload-pack", "gitk", "gml2gv",
    "go", "gofmt", "golem-x86_64-pc-windows-msvc", "gopls", "gpresult", "gpupdate",
    "graphml2gv", "grep", "gv2gml", "gv2gxl", "gvcolor", "gvgen", "gvmap", "gvpack", "gvpr",
    "gxl2dot", "gxl2gv", "head", "hf", "hh", "hostname", "html2image", "html2text", "hvax64",
    "hvc", "hvix64", "hvsievaluator", "icacls", "interpreter", "interpreter-classic",
    "ipconfig", "ipython", "ipython3", "isolationproxy", "isympy", "join", "jq", "jsonschema",
    "jupyter", "jupyter-kernel", "jupyter-kernelspec", "jupyter-migrate", "jupyter-run",
    "jupyter-troubleshoot", "klist", "knowledge-mcp", "kokoro", "ksetup", "ktmutil", "label",
    "link", "litellm", "litellm-proxy", "llama", "lms", "ln", "locator", "lockapphost",
    "lodctr", "logman", "logoff", "logonui", "ls", "lsaiso", "lsass", "makecab", "mako-render",
    "markdown-it", "mcp", "mcporter", "md5sum", "microsoftedgebchost", "microsoftedgecp",
    "microsoftedgesh", "mkdir", "mktemp", "mm2gv", "mode", "more", "mountvol", "msdtc", "msg",
    "msiexec", "mv", "nano-pdf", "nbtstat", "ncu", "ncu-ui", "neato", "net", "net1", "netcfg",
    "netsh", "netstat", "nl", "nltest", "nop", "normalizer", "npm", "nproc", "npx", "nslookup",
    "ntoskrnl", "numfmt", "numpy-config", "nvcc", "nvdebugdump", "nvdisasm", "nvidia-smi",
    "nvlink", "nvprune", "nvspinfo", "od", "onnxruntime_test", "openai", "openssl", "osage",
    "patchwork", "pathchk", "pathping", "pgawk", "pgawk-3.1.6", "phonemize", "pi", "ping",
    "pip", "pip3", "pip3.12", "pip3.14", "piper", "pnputil", "powercfg", "pr", "print",
    "printenv", "printf", "proximityuxhost", "ptx", "ptxas", "pwd", "pybabel", "pyftmerge",
    "pyftsubset", "pygmentize", "pymupdf", "pymupdf-config", "pyrsa-decrypt", "pyrsa-encrypt",
    "pyrsa-keygen", "pyrsa-priv2pub", "pyrsa-sign", "pyrsa-verify", "pywin32_postinstall",
    "pywin32_testall", "qprocess", "query", "quser", "qwinsta", "rdf2dot",
    "rdfgraphisomorphism", "rdfpipe", "rdfs2dot", "readlink", "realpath", "reg", "regini",
    "regsvr32", "relog", "repomix", "rg", "rm", "rmdir", "robocopy", "route", "rundll32",
    "runtimebroker", "rust-analyzer", "rust-gdb", "rust-gdbgui", "rust-lldb", "rustc",
    "rustdoc", "rustfmt", "rustup", "sc", "sccmap", "schtasks", "scp", "searchfilterhost",
    "searchindexer", "searchprotocolhost", "securekernel", "securityhealthhost",
    "securityhealthservice", "sed", "sensordataservice", "sensorruntimebroker", "seq",
    "services", "sessionmsg", "setx", "sfdp", "sftp", "sha1sum", "sha224sum", "sha256sum",
    "sha384sum", "sha512sum", "shellappruntime", "shellhost", "shuf", "shutdown", "sihost",
    "sleep", "smss", "sort", "spacy", "sparqlquery", "split", "spoolsv", "sppsvc", "sqldiff",
    "sqlformat", "sqlite3", "sqlite3_analyzer", "sqlite3_rsync", "ssh", "ssh-add", "ssh-agent",
    "ssh-keygen", "ssh-keyscan", "sshd", "stat", "streamlit", "subst", "sum", "svchost",
    "systeminfo", "systemsettingsbroker", "systemuwplauncher", "tabulate", "tac", "tail",
    "takeown", "tar", "taskhostw", "taskkill", "tasklist", "tb-gcp-uploader", "tee", "telnet",
    "test", "tig", "timeout", "tinker-gui", "tiny-agents", "tokenbrokercookies", "tools-mcp",
    "torchfrtrace", "torchrun", "touch", "tpminit", "tpmtool", "tpmvscmgr", "tpmvscmgrsvr",
    "tqdm", "tr", "tracert", "tred", "tree", "true", "truncate", "tskill", "tsort", "ttx",
    "twopi", "typeperf", "typer", "tzutil", "unexpand", "unflatten", "uniq", "unlink",
    "unlodctr", "unsloth", "updatecli", "uptime", "useraccountbroker", "userinit", "uv",
    "uvicorn", "uvx", "vmcompute", "vmcomputeagent", "vmms", "vmsp", "vmwp", "vsjitdebugger",
    "vssadmin", "vulkaninfo", "w32tm", "wails", "waitfor", "watchmedo", "wbadmin", "wc",
    "websockets", "werfault", "werfaultsecure", "wermgr", "wevtutil", "where", "whoami",
    "wininit", "winlogon", "winrm", "winrs", "wix", "wmiapsrv", "wmiprvse", "wolf-cli",
    "wolker-mcp", "wscript", "wslc", "wslcsession", "wslg", "wslhost", "wslrelay", "wslservice",
    "wuauclt", "wudfcompanionhost", "wudfhost", "wusa", "wwahost", "xargs", "xcopy", "yes",
    "zeroclaw",
];

/// True when the path sits under the Windows folder, e.g. `C:\Windows\System32\xcopy.exe`.
fn in_windows_folder(path: &std::path::Path) -> bool {
    use std::path::Component;
    path.components()
        .find(|c| !matches!(c, Component::Prefix(_) | Component::RootDir))
        .is_some_and(|c| c.as_os_str().eq_ignore_ascii_case("windows"))
}

/// Start Menu filler nobody launches on purpose: uninstallers, readmes,
/// licenses, help files and links to websites.
pub fn looks_like_clutter(item: &AppEntry) -> bool {
    if !matches!(item.kind, ItemKind::Executable | ItemKind::Shortcut) {
        return false;
    }
    let name = item.name.to_lowercase();
    if COMMAND_LINE_TOOLS.contains(&name.as_str()) {
        // Tools installed under the Windows folder (System32 and friends) are
        // clutter wherever they were indexed from; elsewhere only PATH entries count.
        if item.source == "PATH" || in_windows_folder(&item.path) {
            return true;
        }
    }
    let phrases = [
        "uninstall", "uninst", "readme", "read me", "license", "licence", "eula",
        "release notes", "changelog", "change log", "what's new", "whats new",
        "documentation", "user guide", "user manual", "website", "web site",
        "home page", "homepage", "on the web", "report a ", "send feedback",
    ];
    let words = ["help", "faq", "manual", "manuals", "docs", "credits"];
    let document = item.path.extension().is_some_and(|e| {
        ["url", "txt", "htm", "html", "chm", "pdf", "rtf", "md"]
            .iter()
            .any(|x| e.eq_ignore_ascii_case(x))
    });
    document
        || phrases.iter().any(|p| name.contains(p))
        || name
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| words.contains(&w))
}

#[test]
fn clutter_is_recognised_without_catching_real_apps() {
    let entry = |name: &str, path: &str, kind| AppEntry {
        id: String::new(),
        name: name.into(),
        description: String::new(),
        path: path.into(),
        args: None,
        working_dir: None,
        source: String::new(),
        kind,
        is_console: false,
        aliases: Vec::new(),
        pinned: false,
        use_count: 0,
        last_used: 0,
    };
    let exe = ItemKind::Executable;
    for (name, path) in [
        ("Uninstall Foo", "C:\\foo\\unins000.exe"),
        ("Foo README", "C:\\foo\\notepad.exe"),
        ("Foo License", "C:\\foo\\license.rtf"),
        ("AIDA64 Extreme Documentation", "C:\\a\\aida64help.url"),
        ("Python 3.12 Manuals (64-bit)", "C:\\p\\python.exe"),
        ("Foo Help", "C:\\foo\\hh.exe"),
    ] {
        assert!(looks_like_clutter(&entry(name, path, exe)), "{name}");
    }
    for (name, path) in [
        ("Google Chrome", "C:\\g\\chrome.exe"),
        ("HelpNDoc", "C:\\h\\hnd.exe"),
        ("dirtle", "C:\\b\\dirtle.exe"),
        ("Character Map", "C:\\w\\charmap.exe"),
    ] {
        assert!(!looks_like_clutter(&entry(name, path, exe)), "{name}");
    }
    assert!(!looks_like_clutter(&entry("Help", "C:\\x", ItemKind::Location)));
    // Command-line tools are clutter when found on PATH or under the Windows folder.
    let mut xcopy = entry("xcopy", "C:\\Windows\\system32\\xcopy.exe", exe);
    xcopy.source = "PATH".into();
    assert!(looks_like_clutter(&xcopy));
    xcopy.source = "Start Menu".into();
    assert!(looks_like_clutter(&xcopy));
    let mut robocopy = entry("robocopy", "C:\\Windows\\System32\\robocopy.exe", exe);
    robocopy.source = "Start Menu".into();
    assert!(looks_like_clutter(&robocopy));
    let mut moved = entry("xcopy", "C:\\Tools\\xcopy.exe", exe);
    moved.source = "Start Menu".into();
    assert!(!looks_like_clutter(&moved));
    let mut wt = entry("wt", "C:\\b\\wt.exe", exe);
    wt.source = "PATH".into();
    assert!(!looks_like_clutter(&wt));
}

#[test]
fn sort_available_entries_puts_pinned_then_mru_then_alphabetical() {
    let make = |name: &str, source: &str, pinned: bool, use_count: u32, last_used: u64| AppEntry {
        id: name.into(),
        name: name.into(),
        description: String::new(),
        path: format!("C:\\apps\\{name}.exe").into(),
        args: None,
        working_dir: None,
        source: source.into(),
        kind: ItemKind::Executable,
        is_console: false,
        aliases: Vec::new(),
        pinned,
        use_count,
        last_used,
    };

    let mut items = vec![
        make("Zebra", "Taskbar", false, 0, 0),
        make("alpha", "PATH", false, 0, 0),
        make("Beta", "Start Menu", false, 10, 100),
        make("Gamma", "PATH", false, 1, 200),
        make("PinnedOld", "PATH", true, 0, 0),
        make("PinnedRecent", "Start Menu", true, 0, 50),
    ];

    sort_available_entries(&mut items);

    let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "PinnedRecent",
            "PinnedOld",
            "Gamma",
            "Beta",
            "alpha",
            "Zebra",
        ]
    );
}
