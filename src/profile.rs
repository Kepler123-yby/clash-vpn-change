use std::{
    env, fs,
    os::unix::fs::FileTypeExt,
    path::{Path, PathBuf},
};

pub struct Candidate {
    pub address: String,
    pub secret: String,
    pub fallback: bool,
    pub verge: bool,
}

// Mihomo stores these top-level fields as single-line YAML scalars. Leave
// aliases, blocks and escaped double quotes to the explicit configuration path.
fn scalar(raw: &str) -> Option<String> {
    let value = raw.trim();
    if let Some(mut rest) = value.strip_prefix('\'') {
        let mut result = String::new();
        loop {
            let (part, tail) = rest.split_once('\'')?;
            result.push_str(part);
            if let Some(next) = tail.strip_prefix('\'') {
                result.push('\'');
                rest = next;
            } else {
                return trailing_comment(tail).then_some(result);
            }
        }
    }
    if let Some(rest) = value.strip_prefix('"') {
        let (text, tail) = rest.split_once('"')?;
        return (!text.contains('\\') && trailing_comment(tail)).then(|| text.into());
    }
    if value.starts_with(['&', '*', '!', '|', '>', '#']) {
        return None;
    }
    let end = value
        .match_indices('#')
        .find(|(i, _)| value[..*i].ends_with(char::is_whitespace))
        .map_or(value.len(), |(i, _)| i);
    Some(value[..end].trim_end().into())
}

fn trailing_comment(rest: &str) -> bool {
    let rest = rest.trim();
    rest.is_empty() || rest.starts_with('#')
}

fn from_profile(contents: &str, verge: bool) -> Vec<Candidate> {
    let mut socket = String::new();
    let mut http = String::new();
    let mut secret = String::new();
    for line in contents.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let field = match key {
            "external-controller-unix" => &mut socket,
            "external-controller" => &mut http,
            "secret" => &mut secret,
            _ => continue,
        };
        *field = scalar(value).unwrap_or_default();
    }
    let mut candidates = Vec::new();
    if Path::new(&socket).is_absolute() {
        candidates.push(Candidate {
            address: socket,
            secret: String::new(),
            fallback: false,
            verge,
        });
    }
    if !http.is_empty() {
        let host = if let Some(port) = http
            .strip_prefix("0.0.0.0:")
            .or_else(|| http.strip_prefix(':'))
        {
            format!("127.0.0.1:{port}")
        } else if let Some(port) = http.strip_prefix("[::]:") {
            format!("[::1]:{port}")
        } else {
            http
        };
        candidates.push(Candidate {
            address: format!("http://{host}"),
            secret,
            fallback: false,
            verge,
        });
    }
    candidates
}

pub fn directory(variable: &str, default: &str) -> Option<PathBuf> {
    env::var_os(variable)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("HOME")
                .filter(|v| !v.is_empty())
                .map(|home| PathBuf::from(home).join(default))
        })
}

pub fn candidates() -> Vec<Candidate> {
    let config = directory("XDG_CONFIG_HOME", ".config");
    let verge = if cfg!(target_os = "macos") {
        env::var_os("HOME")
            .filter(|home| !home.is_empty())
            .map(|home| PathBuf::from(home).join("Library/Application Support"))
    } else {
        directory("XDG_DATA_HOME", ".local/share")
    };
    let paths = [
        verge.map(|d| d.join("io.github.clash-verge-rev.clash-verge-rev/clash-verge.yaml")),
        config.as_ref().map(|d| d.join("mihomo/config.yaml")),
        config.as_ref().map(|d| d.join("clash/config.yaml")),
    ];
    let mut result = Vec::new();
    for (index, path) in paths.into_iter().enumerate() {
        let Some(path) = path.filter(|p| p.is_file()) else {
            continue;
        };
        if let Ok(profile) = fs::read_to_string(path) {
            result.extend(from_profile(&profile, index == 0));
        }
    }
    let default = "/tmp/verge/verge-mihomo.sock";
    if !result.iter().any(|item| item.address == default)
        && fs::metadata(default).is_ok_and(|m| m.file_type().is_socket())
    {
        result.push(Candidate {
            address: default.into(),
            secret: String::new(),
            fallback: true,
            verge: true,
        });
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_top_level_controller_fields_and_preserves_quoted_secrets() {
        let config = "mixed-port: 7897\n  external-controller: :1234\nexternal-controller-unix: '/tmp/a b' # socket\nexternal-controller: '[::]:9090'\nsecret: 'one''two # three' # note\n";
        let items = from_profile(config, true);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].address, "/tmp/a b");
        assert!(items[0].secret.is_empty());
        assert_eq!(items[1].address, "http://[::1]:9090");
        assert_eq!(items[1].secret, "one'two # three");
    }

    #[test]
    fn skips_unsupported_yaml_and_normalizes_wildcard_listeners() {
        for listener in [":9090", "0.0.0.0:9090", "127.0.0.1:9090"] {
            let items = from_profile(
                &format!("external-controller: {listener} # port\nsecret: &other\n"),
                false,
            );
            assert_eq!(items[0].address, "http://127.0.0.1:9090");
            assert!(items[0].secret.is_empty());
        }
        assert!(from_profile(
            "external-controller: ''\nexternal-controller-unix: relative\n",
            false
        )
        .is_empty());
    }
}
