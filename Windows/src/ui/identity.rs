//! Consistent browser-owned symbols and status labels for tabs and search.
use super::*;
use crate::state::Tab;

fn site_color(domain: &str) -> u32 {
    let index = domain
        .bytes()
        .fold(0u32, |hash, c| hash.wrapping_mul(31).wrapping_add(c as u32));
    super::organizer::accent((index % u32::from(crate::session::PALETTE_SIZE)) as u8)
}
impl App {
    pub(super) fn tab_symbol(
        &self,
        p: &mut Canvas,
        t: &Tab,
        (x, y): (i32, i32),
        bg: u32,
        ink: u32,
    ) {
        if t.url.is_empty() {
            p.logo(x, y, 9, bg, ink);
        } else if let Some(icon) = t.page.as_ref().and_then(|p| p.icon.image.as_ref()) {
            p.rounded(
                bx(x - 10, y - 10, 20, 20),
                6,
                crate::paint::mix(bg, 0xc7d4e8, 38),
            );
            icon.draw(p, bx(x - 9, y - 9, 18, 18));
        } else {
            let domain = host(&t.url);
            let site = domain.trim_start_matches("www.");
            let color = site_color(site);
            let glyph = site
                .chars()
                .next()
                .filter(|c| c.is_alphabetic())
                .or_else(|| t.title.chars().find(|c| c.is_alphanumeric()))
                .unwrap_or('·')
                .to_uppercase()
                .to_string();
            let icon = bx(x - 10, y - 10, 20, 20);
            p.rounded(icon, 7, crate::paint::mix(0x0d1820, color, 42));
            p.text(icon, &glyph, 12, true, color, true);
        }
        let badge = if t.pinned {
            Some(("pin", ink))
        } else if t.parked.is_some() {
            Some(("game", self.colors.secondary_or(0xdbc8ff)))
        } else if !t.url.is_empty()
            && (t.ticket == 0 || t.page.as_ref().is_some_and(|p| p.suspended))
        {
            Some(("pause", self.colors.muted))
        } else {
            None
        };
        if let Some((icon, color)) = badge {
            let (cx, cy) = (x + 8, y + 8);
            p.circle(cx as f32, cy as f32, 7., bg);
            match icon {
                "pause" => {
                    for dx in [-2, 2] {
                        p.line(&[(cx + dx, cy - 3), (cx + dx, cy + 3)], color, 1.55);
                    }
                }
                "pin" => {
                    p.line(&[(cx - 1, cy - 4), (cx + 4, cy + 1)], color, 1.45);
                    p.line(
                        &[
                            (cx + 1, cy - 2),
                            (cx - 2, cy + 1),
                            (cx, cy + 3),
                            (cx + 3, cy),
                        ],
                        color,
                        1.45,
                    );
                    p.line(&[(cx - 4, cy + 4), (cx - 1, cy + 1)], color, 1.4);
                }
                "game" => {
                    // The full toolbar gamepad is wider than a status badge.
                    // Fit it in the same circle as the pin and pause marks.
                    p.line(
                        &[
                            (cx - 5, cy + 3),
                            (cx - 4, cy - 3),
                            (cx + 4, cy - 3),
                            (cx + 5, cy + 3),
                            (cx + 2, cy + 1),
                            (cx - 2, cy + 1),
                            (cx - 5, cy + 3),
                        ],
                        color,
                        1.2,
                    );
                    p.line(&[(cx - 3, cy - 1), (cx - 1, cy - 1)], color, 1.);
                    p.line(&[(cx - 2, cy - 2), (cx - 2, cy)], color, 1.);
                    p.circle((cx + 2) as f32, (cy - 1) as f32, 0.9, color);
                }
                _ => p.icon(icon, cx, cy, color),
            }
        }
    }
    pub(crate) fn tab_detail(&self, t: &Tab) -> String {
        if t.url.is_empty() {
            return String::new();
        }
        let domain = host(&t.url);
        let site = domain.as_str();
        let status = if t.held_for_game {
            "In Play"
        } else if let Some(profile) = t.parked {
            profile.name()
        } else if t.error.is_some() {
            "Load failed"
        } else if t.loading {
            "Loading"
        } else if t.ticket == 0 || t.page.as_ref().is_some_and(|p| p.suspended) {
            "Sleeping"
        } else if t.pinned {
            "Pinned"
        } else if t.engine == Some(Engine::Servo) {
            "Servo"
        } else {
            ""
        };
        if status.is_empty() {
            site.to_owned()
        } else {
            format!("{status}  ·  {site}")
        }
    }
}
