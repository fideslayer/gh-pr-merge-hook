pub(super) const SHELLS: [&str; 5] = ["bash", "sh", "zsh", "dash", "ksh"];
/// Programs that run the command given in their arguments.
pub(super) const WRAPPERS: [&str; 21] = [
    "caffeinate",
    "command",
    "doas",
    "env",
    "exec",
    "find",
    "flock",
    "nice",
    "nix",
    "nix-shell",
    "nohup",
    "rtk",
    "setsid",
    "ssh",
    "stdbuf",
    "su",
    "sudo",
    "time",
    "timeout",
    "watch",
    "xargs",
];
/// Wrappers that also take a whole script as one quoted argument.
pub(super) const SCRIPT_TAKERS: [&str; 6] = ["flock", "nix", "nix-shell", "ssh", "su", "watch"];
