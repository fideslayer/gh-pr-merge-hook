pub(super) struct Flags {
    pub(super) positional: Vec<String>,
    /// Long name or short letter, with its value when it takes one.
    set: Vec<(String, String)>,
}

impl Flags {
    pub(super) fn parse(args: &[String], takes_value: &[&str]) -> Self {
        let mut flags = Flags {
            positional: Vec::new(),
            set: Vec::new(),
        };
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            if arg == "--" {
                flags.positional.extend(args.cloned());
                break;
            } else if let Some(long) = arg.strip_prefix("--") {
                let (name, value) = match long.split_once('=') {
                    Some((name, value)) => (name, value.to_owned()),
                    None if takes_value.contains(&long) => {
                        (long, args.next().cloned().unwrap_or_default())
                    }
                    None => (long, String::new()),
                };
                flags.set.push((name.to_owned(), value));
            } else if arg.len() > 1 && arg.starts_with('-') {
                // A cluster such as `-sd` or `-sRowner/repo`.
                for (i, letter) in arg.char_indices().skip(1) {
                    let name = letter.to_string();
                    if takes_value.contains(&name.as_str()) {
                        let attached = arg.get(i + letter.len_utf8()..).unwrap_or_default();
                        let value = if attached.is_empty() {
                            args.next().cloned().unwrap_or_default()
                        } else {
                            attached.strip_prefix('=').unwrap_or(attached).to_owned()
                        };
                        flags.set.push((name, value));
                        break;
                    }
                    flags.set.push((name, String::new()));
                }
            } else {
                flags.positional.push(arg.clone());
            }
        }
        flags
    }

    pub(super) fn has(&self, names: &[&str]) -> bool {
        self.set
            .iter()
            .any(|(n, v)| names.contains(&n.as_str()) && v != "false")
    }

    pub(super) fn values<'a>(&'a self, names: &'a [&str]) -> impl Iterator<Item = &'a str> {
        self.set
            .iter()
            .filter(|(n, _)| names.contains(&n.as_str()))
            .map(|(_, v)| v.as_str())
    }
}
