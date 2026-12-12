use std::path::PathBuf;

use super::provider::Provider;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    CalDav,
    Ics,
    File,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Account {
    pub name: String,
    pub url: String,
    pub user: String,
    pub password: String,
    pub password_cmd: String,
    pub ics: String,
    pub file: String,
    pub calendars: Vec<String>,
}

impl Account {
    pub fn kind(&self) -> Kind {
        if !self.file.is_empty() {
            Kind::File
        } else if !self.ics.is_empty() {
            Kind::Ics
        } else {
            Kind::CalDav
        }
    }
}

impl Account {
    pub fn secret(&self) -> Option<String> {
        if !self.password.is_empty() {
            return Some(self.password.clone());
        }
        if self.password_cmd.is_empty() {
            return None;
        }
        let out = std::process::Command::new("sh").arg("-c").arg(&self.password_cmd).output().ok()?;
        if !out.status.success() {
            tracing::warn!(account = %self.name, "password command failed");
            return None;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        Some(text.lines().next().unwrap_or("").trim().to_string()).filter(|s| !s.is_empty())
    }

    pub fn wanted(&self, name: &str) -> bool {
        self.calendars.is_empty() || self.calendars.iter().any(|c| c.eq_ignore_ascii_case(name))
    }

    pub fn usable(&self) -> bool {
        match self.kind() {
            Kind::File => true,
            Kind::Ics => true,
            Kind::CalDav => !self.url.is_empty() && !self.user.is_empty() && (!self.password.is_empty() || !self.password_cmd.is_empty()),
        }
    }

    pub fn writable(&self) -> bool {
        self.kind() == Kind::CalDav
    }

    pub fn provider(&self) -> Provider {
        match self.kind() {
            Kind::File => Provider::File,
            Kind::Ics => Provider::Ics,
            Kind::CalDav => Provider::CalDav,
        }
    }
}

pub fn path() -> PathBuf {
    crate::config::config_path("calendars")
}

pub fn parse(text: &str) -> Vec<Account> {
    let mut out: Vec<Account> = Vec::new();
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some(name) = named(line) {
            out.push(Account { name: name.to_string(), ..Account::default() });
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let Some(acct) = out.last_mut() else { continue };
        let value = value.trim().to_string();
        match key.trim().to_ascii_lowercase().as_str() {
            "url" => acct.url = value,
            "user" | "username" => acct.user = value,
            "password" => acct.password = value,
            "password_cmd" | "password-command" => acct.password_cmd = value,
            "ics" | "link" => acct.ics = value,
            "file" | "path" => acct.file = value,
            "calendars" => acct.calendars = value.split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect(),
            _ => {}
        }
    }
    out.retain(|a| a.usable());
    out
}

pub fn host_of(url: &str) -> String {
    let rest = url.split("://").last().unwrap_or(url);
    let host = rest.split('/').next().unwrap_or(rest).split('@').next_back().unwrap_or(rest);
    let name = host.split(':').next().unwrap_or(host);
    if name.is_empty() {
        "CalDAV".to_string()
    } else {
        name.to_string()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct New {
    pub url: String,
    pub user: String,
    pub secret: String,
    pub file: String,
}

pub fn stem_of(path: &str) -> String {
    let name = path.trim_end_matches('/').rsplit('/').next().unwrap_or(path);
    let bare = name.strip_suffix(".ics").unwrap_or(name);
    if bare.is_empty() {
        "Calendar".to_string()
    } else {
        bare.to_string()
    }
}

pub fn suggested(provider: Provider, entry: &New, taken: &[String]) -> String {
    let base = match provider {
        Provider::CalDav => host_of(&entry.url),
        Provider::Ics => host_of(&super::probe::https_of(&entry.url)),
        Provider::File => stem_of(&entry.file),
        other => other.name().to_string(),
    };
    let mut name = base.clone();
    let mut nth = 2;
    while taken.iter().any(|t| t.eq_ignore_ascii_case(&name)) {
        name = format!("{base} {nth}");
        nth += 1;
    }
    name
}

pub fn secret_key(secret: &str) -> &'static str {
    if secret.trim().contains(char::is_whitespace) {
        "password_cmd"
    } else {
        "password"
    }
}

pub fn block(name: &str, provider: Provider, entry: &New) -> String {
    let mut out = format!("[account {name}]\n");
    match provider {
        Provider::File => out.push_str(&format!("file = {}\n", entry.file.trim())),
        Provider::Ics => out.push_str(&format!("ics = {}\n", super::probe::https_of(&entry.url))),
        _ => {
            let url = if provider.preset_url().is_empty() { entry.url.trim().to_string() } else { provider.preset_url().to_string() };
            out.push_str(&format!("url = {url}\n"));
            out.push_str(&format!("user = {}\n", entry.user.trim()));
            out.push_str(&format!("{} = {}\n", secret_key(&entry.secret), entry.secret.trim()));
        }
    }
    out
}

pub fn appended(text: &str, name: &str, provider: Provider, entry: &New) -> String {
    let head = text.trim_end();
    let added = block(name, provider, entry);
    if head.is_empty() {
        added
    } else {
        format!("{head}\n\n{added}")
    }
}

fn named(line: &str) -> Option<&str> {
    let head = line.trim().strip_prefix('[')?.strip_suffix(']')?.trim();
    Some(head.strip_prefix("account").map(str::trim).unwrap_or(head))
}

fn without(text: &str, name: &str, put: Option<String>) -> String {
    let mut out = String::new();
    let mut dropping = false;
    for line in text.lines() {
        if let Some(head) = named(line) {
            dropping = head.eq_ignore_ascii_case(name);
            if let (true, Some(block)) = (dropping, &put) {
                out.push_str(block);
                continue;
            }
        }
        if !dropping {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.trim_end().to_string() + if out.trim().is_empty() { "" } else { "\n" }
}

pub fn removed(text: &str, name: &str) -> String {
    without(text, name, None)
}

pub fn replaced(text: &str, name: &str, provider: Provider, entry: &New) -> String {
    if !parse(text).iter().any(|a| a.name.eq_ignore_ascii_case(name)) {
        return appended(text, name, provider, entry);
    }
    let entry = kept_secret(text, name, entry);
    without(text, name, Some(block(name, provider, &entry)))
}

fn kept_secret(text: &str, name: &str, entry: &New) -> New {
    if !entry.secret.trim().is_empty() {
        return entry.clone();
    }
    let old = parse(text).into_iter().find(|a| a.name.eq_ignore_ascii_case(name));
    let secret = old.map(|a| if a.password.is_empty() { a.password_cmd } else { a.password }).unwrap_or_default();
    New { secret, ..entry.clone() }
}

pub async fn add(provider: Provider, entry: New) -> Result<String, String> {
    let name = suggested(provider, &entry, &load().into_iter().map(|a| a.name).collect::<Vec<_>>());
    let written = name.clone();
    crate::store::update(path(), move |text| Some(appended(&text, &written, provider, &entry))).await;
    Ok(name)
}

pub async fn edit(name: String, provider: Provider, entry: New) -> Result<(), String> {
    crate::store::update(path(), move |text| Some(replaced(&text, &name, provider, &entry))).await;
    Ok(())
}

pub async fn remove(name: String) -> Result<(), String> {
    crate::store::update(path(), move |text| Some(removed(&text, &name))).await;
    Ok(())
}

pub fn load() -> Vec<Account> {
    std::fs::read_to_string(path()).map(|t| parse(&t)).unwrap_or_default()
}

pub async fn find(name: String) -> Option<(Provider, New)> {
    tokio::task::spawn_blocking(move || {
        let account = load().into_iter().find(|a| a.name.eq_ignore_ascii_case(&name))?;
        let provider = account.provider();
        let entry = New {
            url: if provider == Provider::Ics { account.ics.clone() } else { account.url.clone() },
            user: account.user.clone(),
            secret: String::new(),
            file: account.file.clone(),
        };
        Some((provider, entry))
    })
    .await
    .ok()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_become_accounts_and_unusable_ones_are_dropped() {
        let text = "\
# my calendars
[account Fastmail]
url = https://caldav.fastmail.com/dav/
user = user@example.com
password_cmd = pass show caldav/fastmail
calendars = Personal, Work

[account Broken]
url = https://example.com/
";
        let accounts = parse(text);
        assert_eq!(accounts.len(), 1, "an account without credentials is not usable");
        let a = &accounts[0];
        assert_eq!(a.name, "Fastmail");
        assert_eq!(a.url, "https://caldav.fastmail.com/dav/");
        assert_eq!(a.user, "user@example.com");
        assert_eq!(a.password_cmd, "pass show caldav/fastmail");
        assert_eq!(a.calendars, vec!["Personal", "Work"]);
        assert!(a.wanted("personal"), "the filter ignores case");
        assert!(!a.wanted("Birthdays"));
    }

    #[test]
    fn an_account_without_a_calendar_filter_takes_everything() {
        let a = parse("[nextcloud]\nurl = https://cloud.example/remote.php/dav\nusername = user\npassword = hunter2\n");
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].name, "nextcloud");
        assert!(a[0].wanted("anything"));
        assert_eq!(a[0].secret().as_deref(), Some("hunter2"));
    }

    #[test]
    fn a_password_command_supplies_the_secret_and_keeps_it_off_the_command_line() {
        let a = Account { password_cmd: "printf 'from-a-command\\nignored'".into(), ..Account::default() };
        assert_eq!(a.secret().as_deref(), Some("from-a-command"));
        let broken = Account { password_cmd: "exit 3".into(), ..Account::default() };
        assert_eq!(broken.secret(), None);
        assert_eq!(Account::default().secret(), None);
    }

    fn caldav(url: &str, user: &str, secret: &str) -> New {
        New { url: url.into(), user: user.into(), secret: secret.into(), file: String::new() }
    }

    #[test]
    fn a_written_account_reads_back_as_one_and_keeps_what_was_there() {
        let first = appended("", "Fastmail", Provider::Fastmail, &caldav("", "user@example.com", "hunter2"));
        let both = appended(&first, "cloud.example", Provider::Nextcloud, &caldav("https://cloud.example/remote.php/dav", "user", "pass show caldav/next"));
        let accounts = parse(&both);
        assert_eq!(accounts.len(), 2, "{both}");
        assert_eq!(accounts[0].name, "Fastmail");
        assert_eq!(accounts[0].url, "https://caldav.fastmail.com/dav/", "the preset address is written for the user");
        assert_eq!(accounts[0].password, "hunter2");
        assert_eq!(accounts[0].password_cmd, "", "a one word secret is a password");
        assert_eq!(accounts[1].name, "cloud.example");
        assert_eq!(accounts[1].password_cmd, "pass show caldav/next", "a secret with spaces is a command");
        assert!(accounts.iter().all(Account::usable));
        assert_eq!(host_of("https://user@dav.example:8443/path/"), "dav.example");
        assert_eq!(host_of("dav.example"), "dav.example");
    }

    #[test]
    fn two_other_caldav_accounts_on_different_hosts_both_land_as_distinct_writable_blocks() {
        let mine = caldav("https://cal.example.org/", "user", "hunter2");
        let name_mine = suggested(Provider::CalDav, &mine, &[]);
        let text = appended("", &name_mine, Provider::CalDav, &mine);
        let taken: Vec<String> = parse(&text).into_iter().map(|a| a.name).collect();

        let other = caldav("https://dav.example/", "user", "hunter3");
        let name_other = suggested(Provider::CalDav, &other, &taken);
        let text = appended(&text, &name_other, Provider::CalDav, &other);

        let accounts = parse(&text);
        assert_eq!(accounts.len(), 2, "adding a second self hosted server must not replace or merge with the first: {text}");
        assert_eq!(accounts[0].name, "cal.example.org");
        assert_eq!(accounts[1].name, "dav.example");
        assert_ne!(accounts[0].name, accounts[1].name);
        assert!(accounts.iter().all(|a| a.kind() == Kind::CalDav && a.writable() && a.usable()), "{accounts:?}");
    }

    #[test]
    fn a_link_and_a_file_are_accounts_too_and_are_never_written_to() {
        let text = appended("", "example.com", Provider::Ics, &New { url: "webcal://example.com/c.ics".into(), ..New::default() });
        let text = appended(&text, "home", Provider::File, &New { file: "~/calendars/home.ics".into(), ..New::default() });
        let accounts = parse(&text);
        assert_eq!(accounts.len(), 2, "{text}");
        assert_eq!(accounts[0].kind(), Kind::Ics);
        assert_eq!(accounts[0].ics, "https://example.com/c.ics", "a webcal link is stored as https");
        assert_eq!(accounts[1].kind(), Kind::File);
        assert_eq!(accounts[1].file, "~/calendars/home.ics");
        assert!(accounts.iter().all(|a| a.usable() && !a.writable()), "neither takes a new event");
        assert!(parse("[account dav]\nurl = https://a/\nuser = u\npassword = p\n")[0].writable());
    }

    #[test]
    fn an_account_name_is_suggested_from_the_provider_and_never_repeats() {
        let taken = vec!["Fastmail".to_string()];
        assert_eq!(suggested(Provider::Fastmail, &New::default(), &[]), "Fastmail");
        assert_eq!(suggested(Provider::Fastmail, &New::default(), &taken), "Fastmail 2");
        assert_eq!(suggested(Provider::Fastmail, &New::default(), &["Fastmail".into(), "Fastmail 2".into()]), "Fastmail 3");
        assert_eq!(suggested(Provider::CalDav, &caldav("https://dav.example:8443/x/", "u", "p"), &[]), "dav.example");
        assert_eq!(suggested(Provider::Ics, &New { url: "webcal://ics.example/a.ics".into(), ..New::default() }, &[]), "ics.example");
        assert_eq!(suggested(Provider::File, &New { file: "/home/user/calendars/Work.ics".into(), ..New::default() }, &[]), "Work");
        assert_eq!(secret_key("hunter2"), "password");
        assert_eq!(secret_key("pass show x"), "password_cmd");
    }

    #[test]
    fn removing_an_account_takes_its_whole_block_and_leaves_the_rest() {
        let text = "# mine\n[account Fastmail]\nurl = https://caldav.fastmail.com/dav/\nuser = user\npassword = a\n\n[account Work]\nurl = https://dav.example/\nuser = user\npassword = b\n";
        let left = removed(text, "Fastmail");
        let accounts = parse(&left);
        assert_eq!(accounts.len(), 1, "{left}");
        assert_eq!(accounts[0].name, "Work");
        assert!(left.contains("# mine"), "a comment above the blocks survives: {left}");
        assert_eq!(parse(&removed(&left, "work")).len(), 0, "the name is matched without case");
        assert_eq!(removed(&left, "nobody"), left.trim_end().to_string() + "\n", "removing what is not there changes nothing");
    }

    #[test]
    fn replacing_a_block_keeps_its_position_and_leaves_the_others_byte_identical() {
        let text = "# mine\n[account Fastmail]\nurl = https://caldav.fastmail.com/dav/\nuser = user\npassword = a\n\n[account Work]\nurl = https://dav.example/\nuser = user\npassword = b\n\n[account Home]\nurl = https://home.example/\nuser = user\npassword = c\n";
        let updated = replaced(text, "Work", Provider::CalDav, &caldav("https://dav.new.example/", "mon2", "newpass"));
        let accounts = parse(&updated);
        assert_eq!(accounts.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Fastmail", "Work", "Home"], "the edited block stays in the same slot: {updated}");
        assert_eq!(accounts[1].url, "https://dav.new.example/");
        assert_eq!(accounts[1].user, "mon2");
        assert_eq!(accounts[1].password, "newpass");
        assert!(text.lines().next() == updated.lines().next(), "the leading comment is untouched");
        assert!(updated.contains("[account Fastmail]\nurl = https://caldav.fastmail.com/dav/\nuser = user\npassword = a"), "the account before the edited one is byte identical: {updated}");
        assert!(updated.ends_with("[account Home]\nurl = https://home.example/\nuser = user\npassword = c\n"), "the account after the edited one is byte identical: {updated}");
    }

    #[test]
    fn replacing_a_block_with_an_empty_secret_keeps_the_one_that_was_there() {
        let text = appended("", "cal.example.org", Provider::CalDav, &caldav("https://cal.example.org/", "user", "hunter2"));
        let updated = replaced(&text, "cal.example.org", Provider::CalDav, &caldav("https://cal.example.org/", "user", ""));
        let accounts = parse(&updated);
        assert_eq!(accounts.len(), 1, "{updated}");
        assert_eq!(accounts[0].password, "hunter2", "leaving the secret blank keeps the stored one");

        let commanded = appended("", "dav.example", Provider::CalDav, &New { url: "https://dav.example/".into(), user: "user".into(), secret: "pass show caldav/x".into(), file: String::new() });
        let kept = replaced(&commanded, "dav.example", Provider::CalDav, &caldav("https://dav.example/", "user", ""));
        assert_eq!(parse(&kept)[0].password_cmd, "pass show caldav/x", "a kept command secret stays a command");

        let changed = replaced(&commanded, "dav.example", Provider::CalDav, &caldav("https://dav.example/", "user", "fresh"));
        assert_eq!(parse(&changed)[0].password, "fresh", "a new secret replaces the old one");
        assert_eq!(parse(&changed)[0].password_cmd, "", "the old command is gone once a plain password is typed");
    }

    #[test]
    fn replacing_an_account_that_is_not_there_appends_it_instead_of_losing_it() {
        let text = appended("", "Fastmail", Provider::Fastmail, &caldav("", "user@example.com", "hunter2"));
        let updated = replaced(&text, "Ghost", Provider::CalDav, &caldav("https://dav.example/", "user", "hunter2"));
        let accounts = parse(&updated);
        assert_eq!(accounts.len(), 2, "{updated}");
        assert_eq!(accounts[1].name, "Ghost");
    }

    #[test]
    fn an_account_knows_its_own_provider_group() {
        assert_eq!(Account { url: "https://a/".into(), ..Account::default() }.provider(), Provider::CalDav);
        assert_eq!(Account { ics: "https://a/c.ics".into(), ..Account::default() }.provider(), Provider::Ics);
        assert_eq!(Account { file: "~/a.ics".into(), ..Account::default() }.provider(), Provider::File);
    }

    #[test]
    fn comments_and_blank_lines_are_ignored() {
        let a = parse("\n  # nothing here\n[x]\n url = https://a/ # trailing\n user = u\n password = p\n");
        assert_eq!(a[0].url, "https://a/");
    }
}
