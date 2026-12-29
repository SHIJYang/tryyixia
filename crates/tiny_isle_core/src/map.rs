//! Island map: tile elevations, radial channels and routes.

use std::collections::HashMap;

use crate::config::ChapterDef;
use crate::hex::{HEX_DIRS, Hex, Pos};
use crate::tide::{CENTER_ELEVATION, ELEVATIONS, ISLAND_RADIUS, ROUTE_LENGTH};

/// Tile data on the island.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    /// Axial coordinate.
    pub hex: Hex,
    /// Ground-plane centre.
    pub pos: Pos,
    /// Elevation tier 0..=3.
    pub level: u8,
    /// Ground height in world units (centre = 1.06).
    pub elevation: f32,
    /// Channel index 0..4 when this tile is part of a tide channel.
    pub channel: Option<u8>,
    /// Whether it is the beacon tile.
    pub is_center: bool,
    /// Whether a building may be placed here (not centre, not channel).
    pub buildable: bool,
}

/// One of the four tide channels.
#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    /// Index 0..4.
    pub index: u8,
    /// Direction into `HEX_DIRS`.
    pub dir: u8,
    /// Unit direction vector pointing out to sea.
    pub dir_pos: Pos,
}

impl Channel {
    /// Position on the route at parameter `s` (0 = open water, 4 = core),
    /// with a lateral `lane` offset that fades at both ends.
    #[must_use]
    pub fn route_pos(&self, s: f32, lane: f32) -> Pos {
        let s = s.clamp(0.0, ROUTE_LENGTH);
        let along = ROUTE_LENGTH - s;
        let perp = self.dir_pos.perp();
        // Fade the lane offset near the entrance and near the core.
        let taper = (s / 0.7).min(1.0) * ((ROUTE_LENGTH - s) / 0.7).min(1.0);
        self.dir_pos * along + perp * (lane * taper)
    }

    /// Ground position of the outer spawn tile.
    #[must_use]
    pub fn spawn_tile_pos(&self) -> Pos {
        self.dir_pos * ISLAND_RADIUS as f32
    }
}

/// Validated island map.
#[derive(Clone, Debug)]
pub struct IslandMap {
    /// All island tiles in chapter order (91 for radius 5).
    pub tiles: Vec<Tile>,
    /// Hex -> tile index.
    pub index: HashMap<Hex, usize>,
    /// Four radial channels.
    pub channels: [Channel; 4],
}

impl IslandMap {
    /// Builds a map from a validated chapter definition.
    #[must_use]
    pub fn from_chapter(chapter: &ChapterDef) -> Self {
        let mut channels_vec: Vec<Channel> = chapter
            .channels
            .iter()
            .enumerate()
            .map(|(i, &dir)| Channel {
                index: i as u8,
                dir,
                dir_pos: HEX_DIRS[usize::from(dir % 6)].to_pos().normalized(),
            })
            .collect();
        while channels_vec.len() < 4 {
            channels_vec.push(Channel {
                index: channels_vec.len() as u8,
                dir: 0,
                dir_pos: Pos::new(1.0, 0.0),
            });
        }
        let channels: [Channel; 4] = channels_vec
            .try_into()
            .unwrap_or_else(|_| unreachable!("padded to four channels"));

        let channel_of: HashMap<Hex, u8> = channels
            .iter()
            .flat_map(|ch| {
                (1..=ISLAND_RADIUS).map(move |k| (Hex::along(usize::from(ch.dir), k), ch.index))
            })
            .collect();

        let mut tiles = Vec::with_capacity(chapter.tiles.len());
        let mut index = HashMap::new();
        for t in &chapter.tiles {
            let hex = Hex::new(t.q, t.r);
            let is_center = hex == Hex::ZERO;
            let channel = if is_center {
                None
            } else {
                channel_of.get(&hex).copied()
            };
            let elevation = if is_center {
                CENTER_ELEVATION
            } else {
                ELEVATIONS[usize::from(t.level.min(3))]
            };
            let buildable = !is_center && channel.is_none();
            index.insert(hex, tiles.len());
            tiles.push(Tile {
                hex,
                pos: hex.to_pos(),
                level: t.level.min(3),
                elevation,
                channel,
                is_center,
                buildable,
            });
        }
        Self {
            tiles,
            index,
            channels,
        }
    }

    /// Tile by coordinate.
    #[must_use]
    pub fn tile(&self, hex: Hex) -> Option<&Tile> {
        self.index.get(&hex).map(|&i| &self.tiles[i])
    }

    /// Mutable tile by coordinate.
    #[must_use]
    pub fn tile_mut(&mut self, hex: Hex) -> Option<&mut Tile> {
        let i = *self.index.get(&hex)?;
        self.tiles.get_mut(i)
    }

    /// Index of a coordinate.
    #[must_use]
    pub fn tile_index(&self, hex: Hex) -> Option<usize> {
        self.index.get(&hex).copied()
    }

    /// Centre tile.
    #[must_use]
    pub fn center_tile(&self) -> &Tile {
        &self.tiles[self.index[&Hex::ZERO]]
    }

    /// Route position for a channel.
    #[must_use]
    pub fn route_pos(&self, channel: u8, s: f32, lane: f32) -> Pos {
        self.channels[usize::from(channel.min(3))].route_pos(s, lane)
    }

    /// Number of buildable tiles.
    #[must_use]
    pub fn buildable_count(&self) -> usize {
        self.tiles.iter().filter(|t| t.buildable).count()
    }
}

/// Converts a ground position to the tile on the map, if any.
#[must_use]
pub fn hex_at_pos(map: &IslandMap, pos: Pos) -> Option<&Tile> {
    map.tile(Hex::from_pos(pos))
}
