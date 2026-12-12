#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Provider {
    Nextcloud,
    Fastmail,
    Icloud,
    Google,
    CalDav,
    Ics,
    File,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Field {
    #[default]
    Url,
    User,
    Secret,
    Path,
}

pub const ALL: [Provider; 7] = [Provider::Nextcloud, Provider::Fastmail, Provider::Icloud, Provider::Google, Provider::CalDav, Provider::Ics, Provider::File];

impl Provider {
    pub fn name(self) -> &'static str {
        match self {
            Provider::Nextcloud => "Nextcloud",
            Provider::Fastmail => "Fastmail",
            Provider::Icloud => "iCloud",
            Provider::Google => "Google",
            Provider::CalDav => "CalDAV",
            Provider::Ics => "ICS link",
            Provider::File => "Local file",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Provider::Nextcloud => "nextcloud",
            Provider::Fastmail => "fastmail",
            Provider::Icloud => "icloud",
            Provider::Google => "google",
            Provider::CalDav => "caldav",
            Provider::Ics => "ics",
            Provider::File => "file",
        }
    }

    pub fn parse(word: &str) -> Option<Provider> {
        ALL.into_iter().find(|p| p.slug().eq_ignore_ascii_case(word))
    }

    pub fn fields(self) -> &'static [Field] {
        match self {
            Provider::Nextcloud | Provider::CalDav => &[Field::Url, Field::User, Field::Secret],
            Provider::Fastmail | Provider::Icloud => &[Field::User, Field::Secret],
            Provider::Google => &[],
            Provider::Ics => &[Field::Url],
            Provider::File => &[Field::Path],
        }
    }

    pub fn preset_url(self) -> &'static str {
        match self {
            Provider::Fastmail => "https://caldav.fastmail.com/dav/",
            Provider::Icloud => "https://caldav.icloud.com/",
            _ => "",
        }
    }

    pub fn note(self) -> &'static str {
        match self {
            Provider::Google => "Google needs OAuth; an app password with CalDAV is not supported. Add the calendar's secret ICS link instead.",
            _ => "",
        }
    }

    pub fn hint(self, field: Field) -> &'static str {
        match (self, field) {
            (Provider::Nextcloud, Field::Url) => "https://cloud.example/remote.php/dav",
            (Provider::CalDav, Field::Url) => "https://caldav.example/dav/",
            (Provider::Ics, Field::Url) => "https://example.com/calendar.ics",
            (Provider::Icloud, Field::User) => "Apple ID",
            (_, Field::User) => "User name",
            (Provider::Icloud, Field::Secret) => "App-specific password",
            (Provider::Fastmail, Field::Secret) => "App password",
            (_, Field::Secret) => "Password, or a command that prints it",
            (_, Field::Path) => "~/calendars/home.ics",
            (_, Field::Url) => "https://caldav.example/dav/",
        }
    }

    pub fn addable(self) -> bool {
        !matches!(self, Provider::Google)
    }

    pub fn probes(self) -> bool {
        matches!(self, Provider::Nextcloud | Provider::Fastmail | Provider::Icloud | Provider::CalDav | Provider::Ics)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_provider_asks_only_for_what_it_needs() {
        assert_eq!(Provider::Nextcloud.fields(), &[Field::Url, Field::User, Field::Secret]);
        assert_eq!(Provider::CalDav.fields(), &[Field::Url, Field::User, Field::Secret]);
        assert_eq!(Provider::Fastmail.fields(), &[Field::User, Field::Secret]);
        assert_eq!(Provider::Icloud.fields(), &[Field::User, Field::Secret]);
        assert_eq!(Provider::Ics.fields(), &[Field::Url]);
        assert_eq!(Provider::File.fields(), &[Field::Path]);
        assert_eq!(Provider::Google.fields(), &[], "google is a note, not a form");
    }

    #[test]
    fn the_hosted_providers_carry_their_own_address() {
        assert_eq!(Provider::Fastmail.preset_url(), "https://caldav.fastmail.com/dav/");
        assert_eq!(Provider::Icloud.preset_url(), "https://caldav.icloud.com/");
        assert!(Provider::Nextcloud.preset_url().is_empty(), "a self hosted server is asked for");
        assert!(Provider::Icloud.fields().iter().all(|f| *f != Field::Url), "a preset address is not asked for again");
    }

    #[test]
    fn google_cannot_be_added_and_says_why() {
        assert!(!Provider::Google.addable());
        assert!(Provider::Google.note().contains("OAuth"));
        assert!(ALL.iter().filter(|p| !p.addable()).count() == 1);
        assert!(Provider::File.addable() && !Provider::File.probes(), "a local file is checked by reading it, not over the network");
    }

    #[test]
    fn every_provider_has_a_name_and_a_stable_slug() {
        for p in ALL {
            assert!(!p.name().is_empty());
            assert_eq!(Provider::parse(p.slug()), Some(p));
        }
        assert_eq!(Provider::parse("NEXTCLOUD"), Some(Provider::Nextcloud));
        assert_eq!(Provider::parse("nope"), None);
    }

    #[test]
    fn a_field_hint_is_worded_for_its_provider() {
        assert_eq!(Provider::Icloud.hint(Field::User), "Apple ID");
        assert_eq!(Provider::Nextcloud.hint(Field::User), "User name");
        assert!(Provider::Nextcloud.hint(Field::Url).contains("remote.php"));
        assert!(Provider::Ics.hint(Field::Url).ends_with(".ics"));
    }
}
