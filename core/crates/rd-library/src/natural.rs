//! Natural ("human") ordering: `Disc 2` before `Disc 10`.

use std::cmp::Ordering;

/// Compare two strings naturally: runs of digits compare by value, other text
/// compares case-insensitively. Ties fall back to a plain comparison, so the
/// order is total and stable.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a, b);
    loop {
        match (x.chars().next(), y.chars().next()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(cx), Some(cy)) => {
                if cx.is_ascii_digit() && cy.is_ascii_digit() {
                    let (dx, rx) = split_run(x, |c| c.is_ascii_digit());
                    let (dy, ry) = split_run(y, |c| c.is_ascii_digit());
                    let (tx, ty) = (dx.trim_start_matches('0'), dy.trim_start_matches('0'));
                    let ord = tx.len().cmp(&ty.len()).then_with(|| tx.cmp(ty));
                    if ord != Ordering::Equal {
                        return ord;
                    }
                    x = rx;
                    y = ry;
                } else {
                    let ord = cx.to_lowercase().cmp(cy.to_lowercase());
                    if ord != Ordering::Equal {
                        return ord;
                    }
                    x = &x[cx.len_utf8()..];
                    y = &y[cy.len_utf8()..];
                }
            }
        }
    }
}

fn split_run(s: &str, pred: impl Fn(char) -> bool) -> (&str, &str) {
    let end = s.find(|c: char| !pred(c)).unwrap_or(s.len());
    s.split_at(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_numbers_by_value() {
        let mut names = vec![
            "Game (Disc 10).cue",
            "Game (Disc 2).cue",
            "game (disc 1).cue",
            "Game (Disc 1 of 2).cue",
            "Game (Disc 02).cue",
            "Game.m3u",
        ];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(
            names,
            vec![
                "Game (Disc 1 of 2).cue",
                "game (disc 1).cue",
                "Game (Disc 02).cue",
                "Game (Disc 2).cue",
                "Game (Disc 10).cue",
                "Game.m3u",
            ]
        );
    }

    #[test]
    fn is_a_total_order() {
        assert_eq!(natural_cmp("a", "a"), Ordering::Equal);
        assert_eq!(natural_cmp("A", "a"), Ordering::Less, "tie broken by bytes");
        assert_eq!(natural_cmp("a1", "a01"), Ordering::Greater);
        assert_eq!(natural_cmp("", "a"), Ordering::Less);
        assert_eq!(natural_cmp("Disc 9", "Disc 10"), Ordering::Less);
        assert_eq!(
            natural_cmp("x99999999999999999999999", "x1"),
            Ordering::Greater
        );
    }
}
