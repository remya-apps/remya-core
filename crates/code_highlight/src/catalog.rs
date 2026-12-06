//! Curated code themes, pinned to upstream commits and verified by SHA-256.

pub const DEFAULT_LIGHT: &str = "one-light";
pub const DEFAULT_DARK: &str = "one-dark-pro";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Variant {
    Light,
    Dark,
}

impl Variant {
    pub fn name(self) -> &'static str {
        match self {
            Variant::Light => "light",
            Variant::Dark => "dark",
        }
    }
}

pub struct Curated {
    pub id: &'static str,
    pub name: &'static str,
    pub variant: Variant,
    pub url: &'static str,
    pub sha256: &'static str,
}

/// VS Code JSON themes from shikijs/textmate-grammars-themes, pinned to one commit.
macro_rules! tm_themes {
    ($file:literal) => {
        concat!(
            "https://raw.githubusercontent.com/shikijs/textmate-grammars-themes/",
            "8f1828ebccc57930cf0adde9b35ae929584fe191/packages/tm-themes/themes/",
            $file
        )
    };
}

/// Upstream tmTheme files from catppuccin/bat, pinned to one commit.
macro_rules! catppuccin {
    ($file:literal) => {
        concat!(
            "https://raw.githubusercontent.com/catppuccin/bat/",
            "6810349b28055dce54076712fc05fc68da4b8ec0/themes/",
            $file
        )
    };
}

pub const THEMES: &[Curated] = &[
    Curated {
        id: "catppuccin-latte",
        name: "Catppuccin Latte",
        variant: Variant::Light,
        url: catppuccin!("Catppuccin%20Latte.tmTheme"),
        sha256: "a2ddb65bfcf7328802ee4770d1e34ef4093a20fd5c300be3138c99f8a45ed5cb",
    },
    Curated {
        id: "catppuccin-mocha",
        name: "Catppuccin Mocha",
        variant: Variant::Dark,
        url: catppuccin!("Catppuccin%20Mocha.tmTheme"),
        sha256: "395566f08ceb301b936b91c077690ef94f7aeb651b121553f201c99c2bd4aa77",
    },
    Curated {
        id: "tokyo-night",
        name: "Tokyo Night",
        variant: Variant::Dark,
        url: tm_themes!("tokyo-night.json"),
        sha256: "b77b29c07cceabd70495101d64f1acd350965be209fc13f33ec246cc5f06da01",
    },
    Curated {
        id: "dracula",
        name: "Dracula",
        variant: Variant::Dark,
        url: tm_themes!("dracula.json"),
        sha256: "f026b056d5321f7e8469fd811ced975d98e0222a2515d27879f149f751763573",
    },
    Curated {
        id: "github-light",
        name: "GitHub Light",
        variant: Variant::Light,
        url: tm_themes!("github-light.json"),
        sha256: "711147741f72fc0db072b09a28de8bedb8984997d572cee9c52c47fa409f17d8",
    },
    Curated {
        id: "github-dark",
        name: "GitHub Dark",
        variant: Variant::Dark,
        url: tm_themes!("github-dark.json"),
        sha256: "69b7a9693e9814d478a7d1fdafa52c24cb609b0b0832f50c0a415bf988364d91",
    },
    Curated {
        id: DEFAULT_DARK,
        name: "One Dark Pro",
        variant: Variant::Dark,
        url: tm_themes!("one-dark-pro.json"),
        sha256: "0f56954abb6e00ecab99bea771702b61021927393119042e5998a6c1d793c1fc",
    },
    Curated {
        id: DEFAULT_LIGHT,
        name: "One Light",
        variant: Variant::Light,
        url: tm_themes!("one-light.json"),
        sha256: "cd90b4b872605b8bc5bb5c2148927e19f8376ed2740a8100b1c9b525da7cc864",
    },
];

pub fn find(id: &str) -> Option<&'static Curated> {
    THEMES.iter().find(|theme| theme.id == id)
}

pub(crate) fn bundled(id: &str) -> Option<&'static [u8]> {
    match id {
        DEFAULT_LIGHT => Some(include_bytes!("../themes/one-light.json")),
        DEFAULT_DARK => Some(include_bytes!("../themes/one-dark-pro.json")),
        _ => None,
    }
}
