//! An editable input heightmap and recorded writes for synchronous world-generation hooks.
//! Writes change subsequent block reads, but never the starting heightmap.
//! Build the terrain and the feature in the same `test_world::register` call so
//! their keys match. A surface height is the first air block. Supply block names
//! to `Terrain::new` when a hook needs to look up names or tags.
use super::Pos;
use mod_api::{feature::RandomSource as FeatureRandom, *};
use std::cell::OnceCell;
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

type Properties = BTreeMap<String, String>;

pub(crate) struct Terrain {
    pub surface: i32,
    pub floor: BlockKey,
    pub heights: BTreeMap<(i32, i32), i32>,
    pub blocks: BTreeMap<Pos, BlockState>,
    pub bounds: BoundingBox,
    /// Attempted writes outside the current chunk or feature boundary.
    pub outside: Vec<Pos>,
    /// Simulate a failed write within the bounds.
    pub reject: Option<Pos>,
    /// Integer draws in call order. An empty queue selects the first alternative.
    pub draws: VecDeque<i32>,
    pub config: DatapackEntry,
    pub chunk: ChunkPos,
    pub sea: i32,
    pub ground: NoiseBlock,
    pub columns: BTreeMap<(i32, i32), NoiseColumn>,
    /// When specified, this is the only height in the target biome.
    pub biome_y: Option<i32>,
    pub structure_config: Tag,
    pub entities: Vec<Compound>,
    keys: BTreeMap<String, BlockKey>,
    air: BlockKey,
    // A block state's strings must stay addressable while a metadata query borrows them.
    properties: [OnceCell<Properties>; 128],
}

impl Terrain {
    pub fn new(r: &mut dyn Registrar, names: &[&str]) -> Self {
        let keys: BTreeMap<_, _> = ["minecraft:air", "minecraft:dirt"]
            .into_iter()
            .chain(names.iter().copied())
            .map(|id| (id.to_owned(), r.block_key(id)))
            .collect();
        Self {
            air: keys["minecraft:air"],
            floor: keys["minecraft:dirt"],
            surface: 69,
            heights: BTreeMap::new(),
            blocks: BTreeMap::new(),
            bounds: BoundingBox::new(
                [-30_000_000, -64, -30_000_000],
                [30_000_000, 319, 30_000_000],
            ),
            outside: vec![],
            reject: None,
            draws: VecDeque::new(),
            config: DatapackEntry { values: vec![] },
            chunk: ChunkPos::new(0, 0),
            sea: 63,
            ground: NoiseBlock::Solid,
            columns: BTreeMap::new(),
            biome_y: None,
            structure_config: Tag::Compound(Compound::default()),
            entities: vec![],
            keys,
            properties: std::array::from_fn(|_| OnceCell::new()),
        }
    }

    pub fn key(&self, id: &str) -> BlockKey {
        self.keys[id]
    }
    pub fn state(&self, key: BlockKey) -> BlockState {
        BlockStateRecord::new(key, 0).into()
    }
    pub fn state_with(&self, key: BlockKey, properties: &[(&str, &str)]) -> BlockState {
        let props = properties
            .iter()
            .map(|&(k, v)| (k.to_owned(), v.to_owned()))
            .collect();
        self.intern(key, props).into()
    }
    fn intern(&self, key: BlockKey, props: Properties) -> BlockStateRecord {
        if props.is_empty() {
            return BlockStateRecord::new(key, 0);
        }
        for (i, slot) in self.properties.iter().enumerate() {
            if let Some(known) = slot.get() {
                if known != &props {
                    continue;
                }
            } else {
                slot.set(props).unwrap();
            }
            return BlockStateRecord::new(key, 1 + i as u16);
        }
        panic!("too many distinct property sets in a terrain fixture");
    }
    fn properties(&self, state: BlockStateRecord) -> Option<&Properties> {
        self.properties
            .get(state.state.checked_sub(1)? as usize)?
            .get()
    }
    pub fn set(&mut self, pos: Pos, id: &str) {
        self.blocks.insert(pos, self.state(self.key(id)));
    }
    pub fn surface_at(&self, x: i32, z: i32) -> i32 {
        self.heights.get(&(x, z)).copied().unwrap_or(self.surface)
    }
    pub fn at(&self, pos: Pos) -> BlockState {
        let [x, y, z] = pos;
        self.blocks.get(&pos).copied().unwrap_or_else(|| {
            self.state(if y < self.surface_at(x, z) {
                self.floor
            } else {
                self.air
            })
        })
    }
    fn write(&mut self, pos: Pos, state: BlockState) -> bool {
        if !self.bounds.is_inside(pos) {
            self.outside.push(pos);
            return false;
        }
        if Some(pos) == self.reject {
            return false;
        }
        self.blocks.insert(pos, state);
        true
    }
    fn draw(&mut self, bound: i32) -> i32 {
        if bound < 1 {
            return 0;
        }
        let value = self.draws.pop_front().unwrap_or_default();
        assert!(
            (0..bound).contains(&value),
            "scripted draw {value} outside 0..{bound}"
        );
        value
    }
}

impl BlockMetadata for Terrain {
    fn name(&self, key: BlockKey) -> Result<&str, BlockStateError> {
        self.keys
            .iter()
            .find_map(|(id, &b)| (b == key).then_some(id.as_str()))
            .ok_or(BlockStateError::UnknownBlock)
    }
    fn property(
        &self,
        state: BlockStateRecord,
        name: &str,
    ) -> Result<Option<&str>, BlockStateError> {
        Ok(self
            .properties(state)
            .and_then(|props| props.get(name))
            .map(String::as_str))
    }
    fn visit_properties(
        &self,
        state: BlockStateRecord,
        visit: &mut dyn FnMut(&str, &str),
    ) -> Result<(), BlockStateError> {
        if let Some(props) = self.properties(state) {
            for (name, value) in props {
                visit(name, value);
            }
        }
        Ok(())
    }
    fn with(
        &self,
        state: BlockStateRecord,
        name: &str,
        value: &str,
    ) -> Result<BlockStateRecord, BlockStateError> {
        let mut props = self.properties(state).cloned().unwrap_or_default();
        props.insert(name.to_owned(), value.to_owned());
        Ok(self.intern(state.block, props))
    }
    fn of(
        &self,
        key: BlockKey,
        properties: &[StateConstraint],
    ) -> Result<BlockStateRecord, BlockStateError> {
        Ok(self.intern(
            key,
            properties
                .iter()
                .map(|p| (p.name.clone(), p.value.clone()))
                .collect(),
        ))
    }
}

impl FeatureRandom for Terrain {
    fn next_int_bound(&mut self, bound: i32) -> i32 {
        self.draw(bound)
    }
    fn next_int(&mut self) -> i32 {
        self.draws.pop_front().unwrap_or_default()
    }
    fn next_long(&mut self) -> i64 {
        i64::from(FeatureRandom::next_int(self))
    }
    fn next_boolean(&mut self) -> bool {
        self.draw(2) != 0
    }
    fn next_float(&mut self) -> f32 {
        unimplemented!()
    }
    fn next_double(&mut self) -> f64 {
        unimplemented!()
    }
    fn next_gaussian(&mut self) -> f64 {
        unimplemented!()
    }
}

impl FeatureContext for Terrain {
    fn metadata(&self) -> &dyn BlockMetadata {
        self
    }
    fn config(&self) -> &DatapackEntry {
        &self.config
    }
    fn random(&mut self) -> &mut dyn FeatureRandom {
        self
    }
    fn min_y(&mut self) -> Option<i32> {
        Some(self.bounds.min[1])
    }
    fn max_y(&mut self) -> Option<i32> {
        Some(self.bounds.max[1])
    }
    fn seed(&mut self) -> Option<i64> {
        Some(237)
    }
    fn dimension(&mut self) -> Option<&str> {
        Some("minecraft:overworld")
    }
    fn state(&self, key: BlockKey) -> BlockState {
        Terrain::state(self, key)
    }
    fn state_with(&self, key: BlockKey, properties: &[(&str, &str)]) -> BlockState {
        Terrain::state_with(self, key, properties)
    }
    fn is_air(&self, state: BlockState) -> bool {
        state.block() == self.air
    }
    fn block(&mut self, pos: Pos) -> Option<BlockState> {
        Some(self.at(pos))
    }
    fn block_in_tag(&mut self, _: Pos, _: TagKey) -> Option<bool> {
        None
    }
    fn biome(&mut self, _: Pos) -> Option<BiomeKey> {
        None
    }
    fn ensure_can_write(&mut self, pos: Pos) -> bool {
        self.bounds.is_inside(pos)
    }
    fn set_block(&mut self, pos: Pos, state: BlockState, _: BlockUpdateFlags) -> bool {
        self.write(pos, state)
    }
    fn height(&mut self, _: HeightmapType, x: i32, z: i32) -> Option<i32> {
        Some(self.surface_at(x, z))
    }
    fn block_entity(&mut self, _: Pos, _: Compound) -> bool {
        unimplemented!()
    }
}

impl StructureRandom for Terrain {
    fn next_int_bound(&mut self, bound: i32) -> i32 {
        self.draw(bound)
    }
    fn next_long(&mut self) -> i64 {
        FeatureRandom::next_long(self)
    }
    fn next_float(&mut self) -> f32 {
        FeatureRandom::next_float(self)
    }
    fn next_double(&mut self) -> f64 {
        FeatureRandom::next_double(self)
    }
    fn next_boolean(&mut self) -> bool {
        FeatureRandom::next_boolean(self)
    }
}

impl GenerationContext for Terrain {
    fn metadata(&self) -> &dyn BlockMetadata {
        self
    }
    fn chunk(&self) -> ChunkPos {
        self.chunk
    }
    fn seed(&self) -> i64 {
        237
    }
    fn sea_level(&self) -> i32 {
        self.sea
    }
    fn min_y(&self) -> i32 {
        self.bounds.min[1]
    }
    fn max_y(&self) -> i32 {
        self.bounds.max[1]
    }
    fn random(&mut self) -> &mut dyn StructureRandom {
        self
    }
    fn base_height(&mut self, x: i32, z: i32, _: HeightmapType) -> i32 {
        self.surface_at(x, z)
    }
    fn base_columns(&mut self, _: i32, _: i32, _: &[HeightmapType]) -> Vec<Vec<bool>> {
        unimplemented!()
    }
    fn noise_column(&mut self, x: i32, z: i32) -> NoiseColumn {
        self.columns.get(&(x, z)).cloned().unwrap_or_else(|| {
            let min = self.bounds.min[1];
            NoiseColumn::new(
                min,
                vec![self.ground; (self.surface_at(x, z) - min).max(0) as usize],
            )
        })
    }
    fn noise_biome(&mut self, _: [i32; 3]) -> BiomeId {
        unimplemented!()
    }
    fn column_has_valid_biome(&mut self, _: i32, _: i32, min_y: i32, max_y: i32) -> bool {
        self.biome_y.is_none_or(|y| (min_y..=max_y).contains(&y))
    }
    fn config(&self) -> Arc<Tag> {
        Arc::new(self.structure_config.clone())
    }
}

impl PieceContext for Terrain {
    fn metadata(&self) -> &dyn BlockMetadata {
        self
    }
    fn chunk(&self) -> ChunkPos {
        self.chunk
    }
    fn chunk_box(&self) -> BoundingBox {
        self.bounds
    }
    fn random(&mut self) -> &mut dyn StructureRandom {
        self
    }
    fn state(&self, key: BlockKey) -> BlockState {
        Terrain::state(self, key)
    }
    fn state_with(&self, key: BlockKey, properties: &[(&str, &str)]) -> BlockState {
        Terrain::state_with(self, key, properties)
    }
    fn is_air(&self, state: BlockState) -> bool {
        state.block() == self.air
    }
    fn block(&mut self, pos: Pos) -> Option<BlockState> {
        Some(self.at(pos))
    }
    fn set_block(&mut self, pos: Pos, state: BlockState) -> bool {
        self.write(pos, state)
    }
    fn height(&mut self, _: HeightmapType, x: i32, z: i32) -> Option<i32> {
        Some(self.surface_at(x, z))
    }
    fn solid_render(&self, state: BlockState) -> bool {
        state.block() != self.air && self.name(state.block()) != Ok("minecraft:water")
    }
    fn entity(&mut self, nbt: Compound) {
        self.entities.push(nbt)
    }
    fn block_entity(&mut self, _: Pos, _: Compound) {
        unimplemented!()
    }
}

impl LevelHost for Terrain {
    fn block_state(&self, pos: Pos) -> Option<BlockState> {
        Some(self.at(pos))
    }
    fn block_state_id(&self, id: &str) -> Option<BlockState> {
        self.keys.get(id).map(|&key| self.state(key))
    }
    fn face_sturdy(&self, pos: Pos, _: BlockFace, _: SupportType) -> Option<bool> {
        Some(PieceContext::solid_render(self, self.at(pos)))
    }
    fn state_block(&self, state: BlockState) -> Option<&str> {
        self.name(state.block()).ok()
    }
    fn state_property(&self, state: BlockState, key: &str) -> Option<&str> {
        self.property((&state).into(), key).ok().flatten()
    }
    fn block_in_tag(&self, block: BlockKey, tag: &str) -> Option<bool> {
        let id = self.name(block).ok()?;
        match tag {
            "minecraft:logs" => Some(id.ends_with("_log") || id.ends_with("_wood")),
            "minecraft:leaves" => Some(id.ends_with("_leaves")),
            _ => None,
        }
    }
}

impl LevelTicksHost for Terrain {}
