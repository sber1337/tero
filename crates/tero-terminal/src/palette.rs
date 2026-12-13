#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palette {
    pub bg: u32,
    pub fg: u32,
    pub selection: u32,
    pub cursor: u32,
    pub ansi: [u32; 16],
}
pub const NAMES: &[&str] = &[
    "Tero Black",
    "Mint",
    "Amber",
    "Nord",
    "Tokyo Night",
    "Gruvbox",
    "Catppuccin",
    "Solarized Dark",
];
impl Palette {
    pub fn preset(i: usize) -> Self {
        let (bg, fg, selection, ansi) = match i {
            3 => (
                0x2e3440,
                0xd8dee9,
                0x434c5e,
                [
                    0x3b4252, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x88c0d0, 0xe5e9f0,
                    0x4c566a, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x8fbcbb, 0xeceff4,
                ],
            ),
            4 => (
                0x1a1b26,
                0xc0caf5,
                0x364a82,
                [
                    0x15161e, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xa9b1d6,
                    0x565f89, 0xff899d, 0xb2e484, 0xffc777, 0x8db0ff, 0xc7a9ff, 0xa4daff, 0xc0caf5,
                ],
            ),
            5 => (
                0x282828,
                0xebdbb2,
                0x504945,
                [
                    0x282828, 0xcc241d, 0x98971a, 0xd79921, 0x458588, 0xb16286, 0x689d6a, 0xa89984,
                    0x928374, 0xfb4934, 0xb8bb26, 0xfabd2f, 0x83a598, 0xd3869b, 0x8ec07c, 0xfbf1c7,
                ],
            ),
            6 => (
                0x1e1e2e,
                0xcdd6f4,
                0x45475a,
                [
                    0x45475a, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xbac2de,
                    0x585b70, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xa6adc8,
                ],
            ),
            7 => (
                0x002b36,
                0x93a1a1,
                0x174653,
                [
                    0x073642, 0xdc322f, 0x859900, 0xb58900, 0x268bd2, 0xd33682, 0x2aa198, 0xeee8d5,
                    0x586e75, 0xcb4b16, 0x93a1a1, 0x839496, 0x657b83, 0x6c71c4, 0x93a1a1, 0xfdf6e3,
                ],
            ),
            _ => (
                0x010101,
                [0xe9e9ee, 0xade2c1, 0xf2d19a][i.min(2)],
                0x424761,
                [
                    0x1b1c22, 0xff737c, 0x63d69a, 0xefbd69, 0x86acff, 0xd3a5fb, 0x73cdd6, 0xe5e5ea,
                    0x818493, 0xff969c, 0x96edb8, 0xffdd97, 0xa9c6ff, 0xe6bcff, 0xa9eff3, 0xffffff,
                ],
            ),
        };
        Self {
            bg,
            fg,
            selection,
            cursor: fg,
            ansi,
        }
    }
}
