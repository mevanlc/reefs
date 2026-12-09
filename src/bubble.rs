use std::{fs, ops::Range, path::Path};

use color_eyre::eyre::{Result, WrapErr, bail, eyre};
use kdl::KdlNode;
use rand::{Rng, RngExt};

use crate::{config::prop_float, kdl_parse, world::WorldBounds};

const SPAWN_CHANCE_PER_TICK: f64 = 0.30;
const SPAWN_HEIGHT_VARIANCE: i32 = 2;
const RISE_SPEED: Range<f64> = 0.45..1.0;

pub struct Bubbles {
    sizes: Vec<BubbleSize>,
    active: Vec<Bubble>,
}

struct BubbleSize {
    glyph: String,
    grow_chance: f64,
}

struct Bubble {
    x: i32,
    y: f64,
    rise_speed: f64,
    size: usize,
}

impl Bubble {
    fn row(&self) -> i32 {
        self.y.floor() as i32
    }
}

impl Bubbles {
    pub fn load(path: &Path) -> Result<Self> {
        let source =
            fs::read_to_string(path).wrap_err_with(|| format!("reading {}", path.display()))?;
        let doc = kdl_parse::parse_document(path, &source)?;
        let sizes = doc
            .get("sizes")
            .and_then(KdlNode::children)
            .map(|children| children.nodes())
            .filter(|nodes| !nodes.is_empty())
            .ok_or_else(|| eyre!("{} requires at least one bubble size", path.display()))?;

        let mut previous_chance = 1.0;
        let mut tiers = Vec::with_capacity(sizes.len());
        for (index, node) in sizes.iter().enumerate() {
            let glyph = node.name().value();
            if glyph.trim().is_empty()
                || !glyph
                    .bytes()
                    .all(|byte| byte == b' ' || byte.is_ascii_graphic())
            {
                bail!(
                    "{} has an invalid ASCII bubble glyph {glyph:?}",
                    path.display()
                );
            }
            let grow_chance = if index == 0 {
                1.0
            } else {
                let chance = prop_float(node, "grow-chance")
                    .wrap_err_with(|| format!("loading {}", path.display()))?;
                if !(0.0..previous_chance).contains(&chance) {
                    bail!(
                        "{} bubble {glyph:?} grow-chance must be non-negative and less than {previous_chance}",
                        path.display()
                    );
                }
                chance
            };
            tiers.push(BubbleSize {
                glyph: glyph.to_owned(),
                grow_chance,
            });
            previous_chance = grow_chance;
        }

        Ok(Self {
            sizes: tiers,
            active: Vec::new(),
        })
    }

    pub fn tick(&mut self, bounds: WorldBounds, water: Range<i32>, rng: &mut impl Rng) {
        let columns = bounds.start..bounds.end;
        if water.is_empty() || columns.is_empty() {
            self.active.clear();
            return;
        }

        self.active.retain_mut(|bubble| {
            let old_row = bubble.row();
            if !columns.contains(&bubble.x) || !water.contains(&old_row) {
                return false;
            }

            bubble.y -= bubble.rise_speed;
            let row = bubble.row();
            if row < water.start {
                return false;
            }
            if row != old_row
                && let Some(next) = self.sizes.get(bubble.size + 1)
                && rng.random_bool(next.grow_chance)
            {
                bubble.size += 1;
            }
            true
        });

        if rng.random_bool(SPAWN_CHANCE_PER_TICK) {
            let floor_row = water.end - 1;
            let top_spawn_row = (floor_row - SPAWN_HEIGHT_VARIANCE).max(water.start);
            self.active.push(Bubble {
                x: rng.random_range(columns),
                y: f64::from(rng.random_range(top_spawn_row..=floor_row)),
                rise_speed: rng.random_range(RISE_SPEED),
                size: 0,
            });
        }
    }

    pub fn sprites(&self) -> impl Iterator<Item = (i32, i32, &str)> {
        self.active.iter().map(|bubble| {
            (
                bubble.x,
                bubble.row(),
                self.sizes[bubble.size].glyph.as_str(),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use rand::{SeedableRng, rngs::StdRng};

    use super::*;

    #[test]
    fn bubble_grows_one_size_per_row_and_pops_at_the_surface() {
        let mut bubbles =
            Bubbles::load(Path::new("art/world/bubble.kdl")).expect("bubble art loads");
        for size in &mut bubbles.sizes[1..] {
            size.grow_chance = 1.0;
        }
        bubbles.active.push(Bubble {
            x: 13,
            y: 5.0,
            rise_speed: 0.5,
            size: 0,
        });

        let bounds = WorldBounds { start: 10, end: 20 };
        let mut rng = StdRng::seed_from_u64(42);
        assert_eq!(bubbles.sprites().next(), Some((13, 5, ".")));
        for (row, glyph) in (1..=4).rev().zip(["o", "O", "()", "( )"]) {
            for _ in 0..2 {
                bubbles.tick(bounds, 1..9, &mut rng);
                assert_eq!(bubbles.sprites().next(), Some((13, row, glyph)));
            }
        }

        bubbles.active.truncate(1);
        bubbles.tick(bounds, 1..9, &mut rng);
        assert!(
            bubbles
                .sprites()
                .all(|(_, row, glyph)| row >= 6 && glyph == ".")
        );
    }
}
