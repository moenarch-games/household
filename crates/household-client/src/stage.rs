//! What stands on the lot, as render-engine instances: walls cut away towards the camera, floors,
//! furniture, small things, people and the garden. It only reads the simulation.

use crate::figure::{Figure, Pose};
use crate::models::{End, Layer, Models, TALL};
use crate::release::Release;
use crate::shape::Shaper;
use household_sim::catalogue::{Movement, Posture, Prop, Stands};
use household_sim::family::CHILDHOOD;
use household_sim::grid::{Along, Edge, Spot, Tile, Turn};
use household_sim::grow::Ground;
use household_sim::home::{At, Lot, LotId, ObjectId, ThingId, ThingKind, Wall};
use household_sim::person::{Person, PersonId};
use household_sim::picture::{Album, PictureId};
use household_sim::plan::Plan;
use household_sim::task::{Activity, Manner, Spotted, Step};
use household_sim::world::World as Sim;
use render_engine::glam::{Mat4, Vec3};
use render_engine::material::StandardMaterial;
use render_engine::world::{
    Appearance, Instance, InstanceId, MaterialId, MeshId, ShadowCasting, TextureId, World,
};
use std::collections::BTreeMap;
use std::f32::consts::FRAC_PI_2;

/// Linear light of a colour as it is written (sRGB).
pub fn linear(colour: [u8; 3]) -> Vec3 {
    Vec3::from(colour.map(|c| {
        let c = f32::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }))
}

pub fn metres(spot: Spot) -> Vec3 {
    Vec3::new(spot.x as f32 / 1000.0, 0.0, spot.y as f32 / 1000.0)
}

pub fn turned(turn: Turn) -> Mat4 {
    Mat4::from_rotation_y(f32::from(turn.quarters()) * FRAC_PI_2)
}

pub fn instance(layer: Layer, place: Mat4) -> Instance {
    Instance {
        mesh: layer.mesh,
        material: layer.material,
        world_from_local: place,
        skin: None,
        shadow: ShadowCasting::ALL,
        appearance: Appearance::DEFAULT,
        previous_world_from_local: None,
    }
}

/// An instance and how it was last shown.
pub struct Drawn {
    id: InstanceId,
    instance: Instance,
}

impl Drawn {
    pub fn new(world: &mut World, instance: Instance) -> Self {
        let id = world.add_instance(instance);
        Self { id, instance }
    }

    /// Tells the world only of real changes.
    pub fn place(&mut self, world: &mut World, place: Mat4) {
        if self.instance.world_from_local != place {
            self.instance.world_from_local = place;
            world.set_instance(self.id, self.instance);
        }
    }

    fn wear(&mut self, world: &mut World, material: MaterialId) {
        if self.instance.material != material {
            self.instance.material = material;
            world.set_instance(self.id, self.instance);
        }
    }

    pub fn remove(self, world: &mut World) {
        world.remove_instance(self.id);
    }
}

/// How much of the walls is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Walls {
    /// Those that would hide a room are cut down.
    #[default]
    Cut,
    Up,
    Down,
}

impl Walls {
    pub fn next(self) -> Self {
        match self {
            Self::Cut => Self::Up,
            Self::Up => Self::Down,
            Self::Down => Self::Cut,
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Self::Cut => "Walls cut",
            Self::Up => "Walls up",
            Self::Down => "Walls down",
        }
    }
}

/// Something shown for the player alone: a piece about to be put down, a mark on the floor.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub name: String,
    pub place: Mat4,
    pub tint: Vec3,
    pub fade: f32,
}

/// What the stage is to show.
pub struct View<'a> {
    pub sim: &'a Sim,
    pub lot: LotId,
    pub album: &'a Album,
    /// Where people were a step ago, and how far this frame is from there to where they are.
    pub before: &'a BTreeMap<PersonId, Spot>,
    pub share: f32,
    pub seconds: f32,
    pub speed: f32,
    pub walls: Walls,
    pub yaw: f32,
    pub marks: Vec<Mark>,
    /// A piece that is being moved is not shown where it stood.
    pub lifted: Option<ObjectId>,
}

/// How high the kit's floors are, and how far the lawn lies below what stands on them, in metres.
const FLOOR: f32 = 0.012;
const LAWN: f32 = 0.02;

/// What the fixed part of the stage was built from.
#[derive(Clone, PartialEq)]
struct Built {
    walls: BTreeMap<Edge, Wall>,
    floors: BTreeMap<Tile, household_sim::catalogue::Key>,
    objects: Vec<(
        ObjectId,
        household_sim::catalogue::Key,
        Spot,
        Turn,
        Option<PictureId>,
    )>,
    shown: Walls,
    quarter: i32,
    lifted: Option<ObjectId>,
}

struct Leaf {
    edge: Edge,
    parts: Vec<Drawn>,
    open: f32,
}

/// A part that shines while its lamp or screen is on; without an object it is the street's.
struct Shining {
    object: Option<ObjectId>,
    drawn: Drawn,
    dark: MaterialId,
    lit: MaterialId,
}

/// See the module.
pub struct Stage {
    pub models: Models,
    built: Option<Built>,
    solids: Vec<Drawn>,
    leaves: Vec<Leaf>,
    shining: Vec<Shining>,
    garden: Vec<Drawn>,
    garden_of: Option<(i16, i16)>,
    /// The roof nobody sees, which keeps the sun out but for the windows.
    roof: Option<MeshId>,
    speck: MeshId,
    things: Vec<Drawn>,
    things_of: Vec<(ThingId, &'static str, Spot, i32)>,
    /// What is on furniture only now and then: what grows there, the guitar on its stand.
    passing: Vec<Drawn>,
    passing_of: Vec<(String, Mat4)>,
    people: BTreeMap<PersonId, Figure>,
    marks: Vec<Drawn>,
    marks_of: Vec<Mark>,
    pictures: BTreeMap<PictureId, (TextureId, MaterialId)>,
    /// What people here painted.
    paintings: BTreeMap<ObjectId, (TextureId, MaterialId)>,
}

/// Whether a wall is lowered: something indoors lies behind it, seen from the camera.
pub fn is_cut(plan: &Plan, edge: Edge, mode: Walls, yaw: f32) -> bool {
    match mode {
        Walls::Up => false,
        Walls::Down => true,
        Walls::Cut => {
            let [first, second] = edge.tiles();
            // The camera looks along this.
            let (x, z) = (yaw.sin(), -yaw.cos());
            let along = match edge.along {
                Along::X => z,
                Along::Y => x,
            };
            if along.abs() < 0.12 {
                return plan.is_indoors(first) && plan.is_indoors(second);
            }
            plan.is_indoors(if along > 0.0 { second } else { first })
        }
    }
}

fn prop(hands: Prop) -> &'static str {
    match hands {
        Prop::Groceries => "prop.groceries",
        Prop::Pot => "prop.pot",
        Prop::Cake => "prop.cake",
        Prop::Plate => "prop.plate",
        Prop::Dirty => "prop.dirty",
        Prop::Book => "prop.book",
        Prop::Brush => "prop.brush",
        Prop::Can => "prop.can",
        Prop::Snack => "prop.snack",
        Prop::Guitar => "prop.guitar",
        Prop::Saw => "prop.saw",
        Prop::Hoe => "prop.hoe",
    }
}

impl Stage {
    pub fn new(world: &mut World) -> Self {
        let mut speck = Shaper::new(1.0);
        speck.block(Mat4::IDENTITY, Vec3::splat(1e-4), 0.0, 0.0, 1);
        Self {
            models: Models::new(world),
            built: None,
            solids: Vec::new(),
            leaves: Vec::new(),
            shining: Vec::new(),
            garden: Vec::new(),
            garden_of: None,
            roof: None,
            speck: world.add_mesh(&speck.finish()),
            things: Vec::new(),
            things_of: Vec::new(),
            passing: Vec::new(),
            passing_of: Vec::new(),
            people: BTreeMap::new(),
            marks: Vec::new(),
            marks_of: Vec::new(),
            pictures: BTreeMap::new(),
            paintings: BTreeMap::new(),
        }
    }

    /// Takes everything away; the next [`Self::show`] builds it again.
    pub fn clear(&mut self, world: &mut World) {
        let leaves = self.leaves.drain(..).flat_map(|leaf| leaf.parts);
        let all = (self.solids.drain(..))
            .chain(self.garden.drain(..))
            .chain(self.shining.drain(..).map(|part| part.drawn))
            .chain(leaves);
        let all = all.chain(self.things.drain(..));
        for drawn in (all.chain(self.passing.drain(..))).chain(self.marks.drain(..)) {
            drawn.remove(world);
        }
        for figure in std::mem::take(&mut self.people).into_values() {
            figure.remove(world);
        }
        (self.built, self.garden_of) = (None, None);
        self.things_of.clear();
        self.passing_of.clear();
        self.marks_of.clear();
        let pictures = std::mem::take(&mut self.pictures).into_values();
        for (texture, material) in pictures.chain(std::mem::take(&mut self.paintings).into_values())
        {
            world.remove_material(material);
            world.remove_texture(texture);
        }
    }

    pub fn stock(&mut self, world: &mut World, release: Release) {
        self.clear(world);
        self.models.stock(world, release);
    }

    pub fn show(&mut self, world: &mut World, view: &View) {
        let Some(lot) = view.sim.lot(view.lot) else {
            return;
        };
        let catalogue = view.sim.catalogue();
        let quarter = (view.yaw / FRAC_PI_2 * 16.0).floor() as i32;
        let place = |o: &household_sim::home::Object| {
            catalogue
                .kind_of(&o.kind)
                .map_or(o.cell.middle(), |kind| o.middle(kind))
        };
        let is_same = self.built.as_ref().is_some_and(|b| {
            b.shown == view.walls
                && (b.quarter == quarter || view.walls != Walls::Cut)
                && b.lifted == view.lifted
                && b.walls == lot.walls
                && b.floors == lot.floors
                && b.objects.len() == lot.objects.len()
                && (b.objects.iter()).zip(&lot.objects).all(|(b, (id, o))| {
                    b.0 == *id
                        && b.1 == o.kind
                        && b.2 == place(o)
                        && b.3 == o.turn
                        && b.4 == o.picture
                })
        });
        if !is_same {
            self.built = Some(Built {
                walls: lot.walls.clone(),
                floors: lot.floors.clone(),
                objects: (lot.objects.iter())
                    .map(|(&id, o)| (id, o.kind.clone(), place(o), o.turn, o.picture))
                    .collect(),
                shown: view.walls,
                quarter,
                lifted: view.lifted,
            });
            self.build(world, view, lot);
        }
        if self.garden_of != Some(lot.size) {
            self.garden(world, lot);
        }
        self.shine(world, view);
        self.show_things(world, view, lot);
        self.show_passing(world, view, lot);
        self.show_people(world, view);
        self.swing(world, view);
        if self.marks_of != view.marks {
            self.mark(world, &view.marks);
        }
    }

    fn put(&mut self, world: &mut World, name: &str, place: Mat4, tint: Vec3) {
        for layer in self.models.look(world, name) {
            let mut shown = instance(layer, place);
            shown.appearance.tint = tint;
            self.solids.push(Drawn::new(world, shown));
        }
    }

    /// Walls, floors and furniture.
    fn build(&mut self, world: &mut World, view: &View, lot: &Lot) {
        let leaves = self.leaves.drain(..).flat_map(|leaf| leaf.parts);
        for drawn in self.solids.drain(..).chain(leaves) {
            drawn.remove(world);
        }
        let (home, street): (Vec<_>, Vec<_>) =
            (self.shining.drain(..)).partition(|part| part.object.is_some());
        self.shining = street;
        for part in home {
            part.drawn.remove(world);
        }
        let (sim, plan) = (view.sim, view.sim.plan(view.lot));
        let catalogue = sim.catalogue();
        for (tile, key) in &lot.floors {
            let Some(finish) = catalogue.floor(key) else {
                continue;
            };
            let name = finish.model.as_ref().map_or("floor.boards", |m| m.as_str());
            // What stands on a floor stands at height 0, so its boards lie below.
            let at = Vec3::new(f32::from(tile.x) + 0.5, -FLOOR, f32::from(tile.y) + 0.5);
            self.put(
                world,
                name,
                Mat4::from_translation(at),
                linear(finish.colour),
            );
        }
        let gone = |id: &ObjectId| !lot.objects.contains_key(id);
        let gone: Vec<ObjectId> = self.paintings.keys().copied().filter(gone).collect();
        for (texture, material) in gone.iter().filter_map(|id| self.paintings.remove(id)) {
            world.remove_material(material);
            world.remove_texture(texture);
        }
        self.tufts(world, lot);
        for (&edge, wall) in &lot.walls {
            self.wall(world, view, lot, plan, edge, wall);
        }
        self.posts(world, view, lot, plan);
        self.lid(world, lot, plan);
        for (&id, object) in &lot.objects {
            let Some(kind) = catalogue
                .kind_of(&object.kind)
                .filter(|_| view.lifted != Some(id))
            else {
                continue;
            };
            // What hangs on a wall goes down with it.
            if kind.shape.stands == Stands::Wall {
                let behind = object.cell.crossing(object.turn.next().next());
                if behind.is_some_and(|edge| is_cut(plan, edge, view.walls, view.yaw)) {
                    continue;
                }
            }
            let place = Mat4::from_translation(metres(object.middle(kind))) * turned(object.turn);
            let picture = object
                .picture
                .and_then(|id| self.picture(world, view.album, id))
                .or_else(|| {
                    // Of what is made here only what hangs can be a painting.
                    let hangs = kind.shape.stands == Stands::Wall;
                    let made = object.made.as_ref().filter(|_| hangs)?;
                    Some(self.painting(world, id, i32::from(made.quality)))
                });
            for layer in self.models.look(world, kind.shape.model.as_str()) {
                let mut layer = layer;
                if let Some(picture) = picture.filter(|_| self.models.is_picture(layer.material)) {
                    layer.material = picture;
                }
                let mut shown = instance(layer, place);
                // A lamp would stand in its own light.
                if kind.is_flat() || kind.shape.lamp.is_some() {
                    shown.shadow = ShadowCasting::NONE;
                }
                let lit = self.models.lit(layer.material);
                let drawn = Drawn::new(world, shown);
                match lit {
                    Some(lit) => self.shining.push(Shining {
                        object: Some(id),
                        drawn,
                        dark: layer.material,
                        lit,
                    }),
                    None => self.solids.push(drawn),
                }
            }
        }
    }

    /// Lamps that burn and screens somebody watches shine.
    fn shine(&mut self, world: &mut World, view: &View) {
        let sim = view.sim;
        let used: Vec<ObjectId> = (sim.state.people.values())
            .filter(|person| person.lot() == Some(view.lot))
            .filter_map(|person| Some(person.queue.first()?.acting()?.offer?.0))
            .collect();
        for part in &mut self.shining {
            let is_on = match part.object {
                Some(id) => sim.is_lit(view.lot, id) || used.contains(&id),
                None => sim.is_dark(),
            };
            let material = if is_on { part.lit } else { part.dark };
            part.drawn.wear(world, material);
        }
    }

    /// The material that shows a player's picture.
    fn picture(&mut self, world: &mut World, album: &Album, id: PictureId) -> Option<MaterialId> {
        if let Some((_, material)) = self.pictures.get(&id) {
            return Some(*material);
        }
        let texture = crate::picture::texture(album.get(&id)?).ok()?;
        let texture = world.add_texture(&texture);
        let material = world.add_material(&StandardMaterial {
            base_color_texture: Some(texture),
            ..crate::models::plain([1.0; 3], 0.85)
        });
        self.pictures.insert(id, (texture, material));
        Some(material)
    }

    /// The material of something painted here, which nobody has a picture of.
    fn painting(&mut self, world: &mut World, id: ObjectId, quality: i32) -> MaterialId {
        if let Some((_, material)) = self.paintings.get(&id) {
            return *material;
        }
        let texture = world.add_texture(&crate::picture::painted(id.0, quality));
        let material = world.add_material(&StandardMaterial {
            base_color_texture: Some(texture),
            ..crate::models::plain([1.0; 3], 0.85)
        });
        self.paintings.insert(id, (texture, material));
        material
    }

    fn wall(
        &mut self,
        world: &mut World,
        view: &View,
        lot: &Lot,
        plan: &Plan,
        edge: Edge,
        wall: &Wall,
    ) {
        let catalogue = view.sim.catalogue();
        let cut = is_cut(plan, edge, view.walls, view.yaw);
        let middle = Mat4::from_translation(metres(edge.middle()));
        let opening = wall.opening.as_ref().map(|key| key.as_str());
        let full = opening.map_or("wall.side".to_owned(), |key| format!("wall.{key}"));
        // Windows sit higher than a wall that is cut down.
        let is_door = opening.is_some_and(|key| {
            catalogue
                .kind_of(&key.into())
                .is_some_and(|kind| kind.shape.stands == Stands::Door)
        });
        let low = if is_door {
            "wall.door.low"
        } else {
            "wall.side.low"
        };
        for (side, looks) in edge.looks().into_iter().enumerate() {
            let default = if plan.is_indoors(edge.tiles()[side]) {
                "lime"
            } else {
                "render"
            };
            let paint = wall.paint[side].clone().unwrap_or_else(|| default.into());
            let tint = catalogue
                .paint(&paint)
                .map_or(Vec3::ONE, |p| linear(p.colour));
            let (left, right) = ends(lot, edge, side);
            let place = middle * turned(looks);
            let whole = self.models.side(world, &full, left, right);
            let shown = if cut {
                self.models.side(world, low, left, right)
            } else {
                whole.clone()
            };
            for layer in shown {
                let mut shown = instance(layer, place);
                shown.appearance.tint = tint;
                if let (true, Some(whole)) = (cut, whole.first()) {
                    shown.shadow = ShadowCasting::proxy(whole.mesh);
                }
                self.solids.push(Drawn::new(world, shown));
            }
        }
        let along = if edge.along == Along::X {
            middle
        } else {
            middle * Mat4::from_rotation_y(FRAC_PI_2)
        };
        if !(cut && is_door) {
            self.put(
                world,
                if cut { "wall.cap.low" } else { "wall.cap" },
                along,
                Vec3::ONE,
            );
        }
        let Some(key) = opening.filter(|_| !cut) else {
            return;
        };
        self.put(world, key, along, Vec3::ONE);
        let leaf = format!("{key}.leaf");
        if self.models.has(&leaf) {
            let layers = self.models.look(world, &leaf).into_iter();
            let parts = layers.map(|layer| Drawn::new(world, instance(layer, along)));
            self.leaves.push(Leaf {
                edge,
                parts: parts.collect(),
                open: 0.0,
            });
        }
    }

    /// What stands where walls meet or end.
    fn posts(&mut self, world: &mut World, view: &View, lot: &Lot, plan: &Plan) {
        let mut corners: BTreeMap<(i16, i16), bool> = BTreeMap::new();
        for &edge in lot.walls.keys() {
            let tall = !is_cut(plan, edge, view.walls, view.yaw);
            let other = if edge.along == Along::X {
                (edge.x + 1, edge.y)
            } else {
                (edge.x, edge.y + 1)
            };
            for corner in [(edge.x, edge.y), other] {
                *corners.entry(corner).or_default() |= tall;
            }
        }
        for ((x, y), tall) in corners {
            let place = Mat4::from_translation(Vec3::new(f32::from(x), 0.0, f32::from(y)));
            let name = if tall { "wall.post" } else { "wall.post.low" };
            self.put(world, name, place, Vec3::ONE);
        }
    }

    /// The roof that only casts.
    fn lid(&mut self, world: &mut World, lot: &Lot, plan: &Plan) {
        let mut slab = Shaper::new(1.0);
        let mut any = false;
        for tile in lot.tiles().filter(|&tile| plan.is_indoors(tile)) {
            let at = Vec3::new(
                f32::from(tile.x) + 0.5,
                TALL + 0.05,
                f32::from(tile.y) + 0.5,
            );
            slab.block(
                Mat4::from_translation(at),
                Vec3::new(0.52, 0.04, 0.52),
                0.0,
                0.0,
                1,
            );
            any = true;
        }
        if let Some(old) = self.roof.take() {
            world.remove_mesh(old);
        }
        if !any {
            return;
        }
        let mesh = world.add_mesh(&slab.finish());
        self.roof = Some(mesh);
        let layer = Layer {
            mesh: self.speck,
            material: self.models.palette.plain,
        };
        let mut shown = instance(layer, Mat4::IDENTITY);
        shown.shadow = ShadowCasting::proxy(mesh);
        self.solids.push(Drawn::new(world, shown));
    }

    /// Grass and a flower here and there, but not through a floor.
    fn tufts(&mut self, world: &mut World, lot: &Lot) {
        for x in -8..lot.size.0 + 8 {
            for y in -8..lot.size.1 {
                let chance = (i32::from(x) * 7919 + i32::from(y) * 104_729).unsigned_abs() % 97;
                let name = match chance {
                    0..34 => "garden.tuft",
                    34..38 => "garden.flower",
                    _ => continue,
                };
                if lot.floors.contains_key(&Tile::new(x, y)) {
                    continue;
                }
                let at = Vec3::new(f32::from(x) + 0.5, -LAWN, f32::from(y) + 0.5);
                let turn = Mat4::from_rotation_y(chance as f32);
                self.put(world, name, Mat4::from_translation(at) * turn, Vec3::ONE);
            }
        }
    }

    /// Lawn, hedge and street around the lot.
    fn garden(&mut self, world: &mut World, lot: &Lot) {
        for drawn in self.garden.drain(..) {
            drawn.remove(world);
        }
        for part in self.shining.extract_if(.., |part| part.object.is_none()) {
            part.drawn.remove(world);
        }
        self.garden_of = Some(lot.size);
        let (w, d) = (f32::from(lot.size.0), f32::from(lot.size.1));
        let mut all: Vec<(&str, Mat4)> = Vec::new();
        let at = |x: f32, z: f32| Mat4::from_translation(Vec3::new(x, 0.0, z));
        for i in -7..14_i16 {
            // Backwards from where the street begins, wherever that is.
            for j in 0..18_i16 {
                let (x, z) = (f32::from(i) * 4.0 + 2.0, d - 2.0 - f32::from(j) * 4.0);
                let below = Mat4::from_translation(Vec3::Y * -LAWN);
                all.push(("garden.lawn", at(x, z) * below));
            }
            all.push(("garden.street", at(f32::from(i) * 4.0 + 2.0, d)));
        }
        let quarter = Mat4::from_rotation_y(FRAC_PI_2);
        for i in 0..lot.size.0 {
            all.push(("garden.hedge", at(f32::from(i) + 0.5, -0.35)));
            // Open where one comes in.
            if (i - lot.gate.x / 2).abs() > 1 {
                all.push(("garden.fence", at(f32::from(i) + 0.5, d - 0.1)));
            }
        }
        for j in 0..lot.size.1 {
            for x in [-0.35, w + 0.35] {
                all.push(("garden.hedge", at(x, f32::from(j) + 0.5) * quarter));
            }
        }
        for (x, z, turn) in [
            (-3.5, 2.0, 0.4),
            (w + 3.0, 4.5, 2.0),
            (3.0, -3.6, 1.0),
            (w - 2.5, -4.4, 4.0),
            (-4.2, d - 3.0, 3.1),
            (w + 4.6, d - 2.0, 5.0),
        ] {
            all.push(("garden.tree", at(x, z) * Mat4::from_rotation_y(turn)));
        }
        for x in [-6.0, 2.0 + w] {
            all.push(("garden.streetlamp", at(x, d + 0.5)));
        }
        for (name, place) in all {
            for layer in self.models.look(world, name) {
                let lit = self.models.lit(layer.material);
                let mut shown = instance(layer, place);
                if lit.is_some() {
                    shown.shadow = ShadowCasting::NONE;
                }
                let drawn = Drawn::new(world, shown);
                match lit {
                    Some(lit) => self.shining.push(Shining {
                        object: None,
                        drawn,
                        dark: layer.material,
                        lit,
                    }),
                    None => self.garden.push(drawn),
                }
            }
        }
    }

    fn show_things(&mut self, world: &mut World, view: &View, lot: &Lot) {
        let catalogue = view.sim.catalogue();
        let shown = lot.things.iter().filter_map(|(&id, thing)| {
            let name = match thing.kind {
                ThingKind::Meal { cake: true, .. } => "prop.cake",
                ThingKind::Meal { .. } => "prop.pot",
                ThingKind::Helping { .. } => "prop.plate",
                ThingKind::Dirty { .. } => "prop.dirty",
            };
            let spot = lot.thing_spot(catalogue, thing)?;
            let height = match thing.at {
                At::Slot { object, slot } => {
                    let (_, kind) = lot.object(catalogue, object)?;
                    kind.shape.slots.get(usize::from(slot))?.1
                }
                _ => 15,
            };
            Some((id, name, spot, height))
        });
        let shown: Vec<_> = shown.collect();
        if shown == self.things_of {
            return;
        }
        for drawn in self.things.drain(..) {
            drawn.remove(world);
        }
        for &(id, name, spot, height) in &shown {
            let at = metres(spot) + Vec3::Y * height as f32 / 1000.0;
            let place = Mat4::from_translation(at) * Mat4::from_rotation_y(id.0 as f32 * 2.4);
            for layer in self.models.look(world, name) {
                self.things.push(Drawn::new(world, instance(layer, place)));
            }
        }
        self.things_of = shown;
    }

    /// What a piece carries for now, if the kit has a model of it: `.idle` while nobody has taken
    /// it, `.used` while somebody is at it, and `.sown`, `.young` and `.ripe` as something grows.
    fn show_passing(&mut self, world: &mut World, view: &View, lot: &Lot) {
        let errands = |acting: bool| -> Vec<ObjectId> {
            let here = view.sim.state.people.values();
            here.filter(|person| person.lot() == Some(view.lot))
                .filter_map(|person| person.queue.first())
                .filter_map(|task| if acting { task.acting() } else { task.errand() })
                .filter_map(|errand| Some(errand.offer?.0))
                .collect()
        };
        let (taken, used) = (errands(false), errands(true));
        let mut shown: Vec<(String, Mat4)> = Vec::new();
        for (id, object, kind) in lot.furniture(view.sim.catalogue()) {
            if view.lifted == Some(id) {
                continue;
            }
            let model = kind.shape.model.as_str();
            let mut add = |how: &str| {
                let name = format!("{model}.{how}");
                if self.models.has(&name) {
                    let place = Mat4::from_translation(metres(object.middle(kind)));
                    shown.push((name, place * turned(object.turn)));
                }
            };
            match object.ground(kind) {
                Some(Ground::Growing(..30) | Ground::Dry(..30)) => add("sown"),
                Some(Ground::Growing(_) | Ground::Dry(_)) => add("young"),
                Some(Ground::Ripe) => add("ripe"),
                Some(Ground::Bare) | None => {}
            }
            if used.contains(&id) {
                add("used");
            }
            if !taken.contains(&id) {
                add("idle");
            }
        }
        if shown == self.passing_of {
            return;
        }
        for drawn in self.passing.drain(..) {
            drawn.remove(world);
        }
        for (name, place) in &shown {
            for layer in self.models.look(world, name) {
                self.passing
                    .push(Drawn::new(world, instance(layer, *place)));
            }
        }
        self.passing_of = shown;
    }

    fn show_people(&mut self, world: &mut World, view: &View) {
        let here: Vec<(PersonId, &Person)> = (view.sim.state.people.iter())
            .filter(|(_, p)| p.lot() == Some(view.lot))
            .map(|(&id, p)| (id, p))
            .collect();
        let gone: Vec<PersonId> = (self.people.keys().copied())
            .filter(|id| !here.iter().any(|(h, _)| h == id))
            .collect();
        for id in gone {
            if let Some(figure) = self.people.remove(&id) {
                figure.remove(world);
            }
        }
        for (id, person) in here {
            let pose = pose(view, id, person);
            let is_new = self
                .people
                .get(&id)
                .is_none_or(|f| !f.is_dressed_as(&person.look));
            if is_new {
                if let Some(old) = self.people.remove(&id) {
                    old.remove(world);
                }
                let figure = Figure::new(world, &mut self.models, &person.look, pose);
                self.people.insert(id, figure);
            }
            if let Some(figure) = self.people.get_mut(&id) {
                figure.show(world, &mut self.models, pose, view.seconds, view.speed);
            }
        }
    }

    /// Doors open for whoever comes near.
    fn swing(&mut self, world: &mut World, view: &View) {
        for leaf in &mut self.leaves {
            let middle = metres(leaf.edge.middle());
            let near = self.people.values().any(|f| f.at().distance(middle) < 0.95);
            let to = if near { 1.0 } else { 0.0 };
            leaf.open +=
                (to - leaf.open) * (1.0 - (-7.0 * view.seconds * view.speed.max(1.0)).exp());
            let turn = if leaf.edge.along == Along::X {
                0.0
            } else {
                FRAC_PI_2
            };
            // The hinge is at the leaf's own origin, at one side of the opening.
            let place = Mat4::from_translation(middle)
                * Mat4::from_rotation_y(turn)
                * Mat4::from_translation(Vec3::new(-0.39, 0.0, 0.0))
                * Mat4::from_rotation_y(-1.5 * leaf.open);
            for part in &mut leaf.parts {
                part.place(world, place);
            }
        }
    }

    fn mark(&mut self, world: &mut World, marks: &[Mark]) {
        for drawn in self.marks.drain(..) {
            drawn.remove(world);
        }
        self.marks_of = marks.to_vec();
        for mark in marks {
            for layer in self.models.look(world, &mark.name) {
                let mut shown = instance(layer, mark.place);
                shown.shadow = ShadowCasting::NONE;
                shown.appearance = Appearance {
                    tint: mark.tint,
                    fade: mark.fade,
                };
                self.marks.push(Drawn::new(world, shown));
            }
        }
    }

    /// Where somebody is seen now.
    pub fn whereabouts(&self, id: PersonId) -> Option<Vec3> {
        self.people.get(&id).map(Figure::at)
    }
}

/// How a side of a wall ends to its left and right, seen from before it.
fn ends(lot: &Lot, edge: Edge, side: usize) -> (End, End) {
    let has = |x: i16, y: i16, along: Along| {
        lot.walls.contains_key(&Edge {
            level: edge.level,
            y,
            x,
            along,
        })
    };
    let (x, y) = (edge.x, edge.y);
    let second = side == 1;
    // At each corner: a wall on this side, the same wall going on, a wall on the other side.
    let at = |on_side: bool, goes_on: bool, on_other: bool| {
        if on_side {
            End::Inner
        } else if goes_on || !on_other {
            End::Straight
        } else {
            End::Outer
        }
    };
    let (low, high) = match edge.along {
        Along::X => {
            // Beyond the corner to the north and to the south.
            let of = |x: i16| (has(x, y - 1, Along::Y), has(x, y, Along::Y));
            let pick = |(north, south): (bool, bool)| {
                if second {
                    (south, north)
                } else {
                    (north, south)
                }
            };
            let ((a, b), (c, d)) = (pick(of(x)), pick(of(x + 1)));
            (
                at(a, has(x - 1, y, Along::X), b),
                at(c, has(x + 1, y, Along::X), d),
            )
        }
        Along::Y => {
            let of = |y: i16| (has(x - 1, y, Along::X), has(x, y, Along::X));
            let pick =
                |(west, east): (bool, bool)| if second { (east, west) } else { (west, east) };
            let ((a, b), (c, d)) = (pick(of(y)), pick(of(y + 1)));
            (
                at(a, has(x, y - 1, Along::Y), b),
                at(c, has(x, y + 1, Along::Y), d),
            )
        }
    };
    // The model's −x end: west for a side that looks south, south for one that looks east.
    match (edge.along, second) {
        (Along::X, true) | (Along::Y, false) => (low, high),
        (Along::X, false) | (Along::Y, true) => (high, low),
    }
}

/// Where somebody is shown, and doing what.
fn pose(view: &View, id: PersonId, person: &Person) -> Pose {
    let sim = view.sim;
    let task = person.queue.first();
    let was = view.before.get(&id).copied().unwrap_or(person.spot);
    let mut at = metres(was).lerp(metres(person.spot), view.share);
    let (x, y) = person.facing;
    let mut pose = Pose {
        at,
        yaw: (x as f32).atan2(y as f32),
        movement: Movement::Stand,
        posture: Posture::Stand,
        height: 0.0,
        prop: person.hands.map(prop),
        // A child has a body of its own, and grows a little in it.
        size: person.age.filter(|_| person.is_child()).map_or(1.0, |age| {
            0.94 + 0.16 * f32::from(age.min(CHILDHOOD)) / f32::from(CHILDHOOD)
        }),
    };
    let talked_to = person
        .heeds
        .and_then(|by| sim.person(by))
        .and_then(|by| by.queue.first());
    match task.map(|task| &task.step) {
        Some(Step::Walk { way, .. }) if !way.is_empty() => {
            pose.movement = Movement::Walk;
            // Two who meet go past each other, not through each other.
            let others = sim
                .state
                .people
                .iter()
                .filter(|(other, p)| **other != id && p.lot() == person.lot());
            for (_, other) in others {
                let gap = metres(other.spot) - at;
                if gap.length() < 0.75 {
                    let side = Vec3::new(-(y as f32), 0.0, x as f32) / 1000.0;
                    at += side * (0.75 - gap.length()) * 0.35;
                }
            }
            pose.at = at;
            return pose;
        }
        Some(Step::Act { errand, .. }) => {
            pose.movement = errand.movement;
            let place = match errand.at {
                Spotted::Place { object, place } => {
                    (sim.lot(view.lot)).and_then(|lot| lot.place(sim.catalogue(), object, place))
                }
                _ => None,
            };
            if let Some((spot, looks, posture, height)) = place {
                pose.at = metres(spot);
                (pose.posture, pose.height) = (posture, height as f32 / 1000.0);
                pose.yaw = f32::from(looks.quarters()) * FRAC_PI_2;
            }
        }
        _ => {}
    }
    if let (Some(task), true) = (talked_to, pose.posture == Posture::Stand)
        && task.acting().is_some()
        && matches!(pose.movement, Movement::Stand)
    {
        pose.movement = match (task.what, task.tally.1) {
            (
                Activity::Talk {
                    manner: Manner::Quarrel,
                    ..
                },
                _,
            ) => Movement::Quarrel,
            (
                Activity::Talk {
                    manner: Manner::Joke,
                    ..
                },
                1,
            ) => Movement::Laugh,
            _ => Movement::Listen,
        };
    }
    pose
}
