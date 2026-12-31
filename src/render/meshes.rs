//! Simple low-poly shapes, so that units and structures can be told apart at a glance.
//! Each shape fits in a box from -0.5 to 0.5 on every axis, faces +Y, and is scaled per instance.

use glam::Vec3;

mod breakers;
mod builder;
mod directorate;
mod garrison;
mod scenery;

use builder::*;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    Cube,
    /// The commander's upper body, which turns to face its work.
    Commander,
    /// The commander's legs, which face the way it walks.
    CommanderLegs,
    /// The engineer's construction arm, which turns to face its work.
    Engineer,
    /// The engineer's hull, which faces the way it drives.
    EngineerHull,
    /// The bot's upper body and gun, which turn to aim.
    Bot,
    BotLegs,
    HeavyWalkerLegs,
    /// The tank's turret and gun, which swivel to aim.
    Tank,
    TankHull,
    /// The artillery's barrel, which swivels to aim.
    Artillery,
    ArtilleryHull,
    Factory,
    Extractor,
    Generator,
    /// Twin bulk silos joined by a loading bridge.
    Storage,
    /// The point defense's gun, which swivels to aim.
    PointDefense,
    PointDefenseBase,
    Shell,
    /// A body with fins, pointing along +Y.
    Missile,
    Wreck,
    /// A conifer: a thin trunk under tiers of boughs.
    Tree,
    /// A squat, many-sided boulder.
    Rock,
    /// A pylon with an emitter on top.
    ShieldGenerator,
    /// A box with a launch rail tilted up.
    MissileLauncher,
    /// A low base with a tall laser mast.
    MissileDefense,
    /// A wide, low block with a hatch on top.
    NukeSilo,
    /// A drum with a ring of launch tubes.
    StrategicInterceptorSilo,
    /// A mast with a tilted dish.
    Radar,
    /// A cone wrapped in rings.
    StealthGenerator,
    /// A slab with four pillars around a glowing core, under a ring.
    RigYard,
    /// A wide, low drum with three stacks.
    GeothermalPlant,
    /// A block wrapped in rings.
    Fabricator,
    /// A fighter: a slim body with swept delta wings and a tail fin, pointing along +Y.
    Aircraft,
    /// A thick body with long straight wings and a tailplane, pointing along +Y.
    Bomber,
    /// A turret with two barrels raised to the sky, which swivels to aim.
    AntiAirGun,
    /// A low deck with four round landing pads and a control tower.
    Airfield,
    /// A gunship: a thick body under a rotor disc, with a tail boom, pointing along +Y.
    Gunship,
    /// A heavy jet with long, swept wings, pointing along +Y.
    StrategicBomber,
    /// A turret with one short, fat barrel raised to the sky, which swivels to aim.
    FlakGun,
    /// A turret carrying a box of missiles raised to the sky, which swivels to aim.
    SamLauncher,
    /// A heavy gun on a low armored base, its long barrel raised high, which swivels to aim.
    ArtilleryGun,
    /// Two long piers with a gantry across them, for building ships between.
    NavalFactory,
    /// A short hull with a square stern, one gun forward, and a team-colored helipad aft,
    /// pointing along +Y.
    Frigate,
    /// A long, lean hull with a long raked bow and a gun at each end.
    Destroyer,
    /// A hull widest amidships, with radar houses out past its sides on sponsons, so that from
    /// above it is a cross, and missile cells fore and aft.
    Cruiser,
    /// A broad hull with a blunt, round bow and three twin-gun turrets around a stepped tower.
    Battleship,
    /// A long, narrow hull with both turrets forward of a raked tower and missile cells aft.
    Battlecruiser,
    /// A low, rounded hull with a tower amidships.
    Submarine,
    /// A longer submarine with two rows of glowing missile hatches.
    MissileSubmarine,
    /// A trimaran: a slim hull between two outriggers, joined by a team-colored cross deck under
    /// a tall emitter mast.
    EscortCorvette,
    /// The tier 2 land factory: a rail-mounted bridge crane between twin stacks.
    FactoryT2,
    /// The land factory at tier 3: twin side gantries around an open assembly lane.
    FactoryT3,
    /// An arched hangar with a runway and a control tower.
    AirFactory,
    AirFactoryT2,
    AirFactoryT3,
    /// The tier 2 power generator: two cooling towers around a glowing core.
    GeneratorT2,
    /// The tier 3 power generator: a domed reactor ringed with vents.
    GeneratorT3,
    /// The tier 2 extractor: a bank of three hydraulic cylinders around a wellhead.
    ExtractorT2,
    /// The tier 3 extractor: a four-legged drilling tower topped by a crown block.
    ExtractorT3,
    /// The tier 2 naval factory: a covered workshop and a single pier-mounted jib crane.
    NavalFactoryT2,
    /// The tier 3 naval factory: a twin-girder bridge crane spanning the illuminated slip.
    NavalFactoryT3,
    /// Scaffolding around a structure being built: posts at the corners and rails between them.
    Scaffold,
    /// A ball of fire, glowing, for explosions.
    Fireball,
    /// A lumpy cloud of three balls, for smoke and missile trails.
    Smoke,
    /// A flat ring of foam on the water, for ships' wakes.
    Wake,
    /// A flat square laid on the ground, for craters and scorch marks, which the shader cuts round.
    Scar,
    /// A heavy fighter, pointing along +Y: a canard delta with a long nose, its wing set far
    /// back, two engines, and two tail fins.
    AirSuperiority,
    /// A long gunship with two rotors, pointing along +Y.
    HeavyGunship,
    /// A light four-wheeled car with a radar mast and a small gun.
    LandScout,
    /// A bot's upper body with a gatling arm and a grenade launcher on its shoulder.
    GrenadierWalker,
    /// A shield emitter on a tracked hull: a mast with a glowing ring and an orb.
    ShieldEmitter,
    /// A broad armored bot's upper body, with a cannon in each arm and shield emitters.
    HeavyWalker,
    /// A bulky bot's upper body, with one heavy cannon over its shoulder.
    SiegeWalker,
    /// A short, wide wedge of a boat with torpedo tubes along its sides and a team-colored
    /// chevron on its foredeck.
    TorpedoBoat,
    /// A gatling turret for the heavy point defense.
    HeavyPointDefense,
    /// A wall section: a block with crenellations along the top.
    Wall,
    /// An air transport, pointing along +Y: a long body with a cargo bay under it and a fan
    /// in a ring at each side.
    Transport,
    /// A recon plane, pointing along +Y: a slim body on long, straight, narrow wings, a T-tail,
    /// and a radar disc on a pylon over its back.
    Scout,
    /// A strike fighter, pointing along +Y: wings swept back, two tail fins, two engines, and
    /// bomb canisters under its wings.
    FighterBomber,
    /// A torpedo bomber, pointing along +Y: twin booms joined by a tailplane, either side of a
    /// short pod on straight wings, with a long torpedo slung under the pod.
    TorpedoBomber,
    /// A shield's dome: an open half-sphere, drawn see-through.
    Dome,
    /// Flat, around the feet of a selected mobile unit.
    SelectionRing,
    /// Flat, around the footprint of a selected structure.
    SelectionBox,
    /// A heavy tank's hull: wide tracks under armored skirts, a long sloped front, and engine
    /// grilles at the back.
    HeavyTankHull,
    /// A heavy tank's big turret, with a long gun, a cupola, and a bustle rack.
    HeavyTank,
    /// A hovercraft's hull: a slab with its corners cut off, on a rubber skirt, with two big
    /// team-colored fan ducts at the stern.
    HoverHull,
    /// A long, light six-wheeled truck, with a cab in front and a pedestal on its bed.
    WheeledHull,
    /// A self-propelled heavy gun: a sloped casemate with a team-colored roof and a very long
    /// barrel.
    HeavyArtillery,
    /// A long, low team-colored box of missile tubes along a truck's bed.
    MissileRack,
    /// A bank of energy cells with glowing caps, on a slab.
    EnergyStorage,
    /// A sonar float with a hydrophone mast.
    Sonar,
    /// A deep scan array: a great sensor sphere on a tripod.
    DeepScan,
    /// The concrete foundation a structure on land stands on, with the team's corner marks.
    Apron,
    /// A long, narrow eight-wheeled truck with a cab in front, under a missile launcher's box.
    MissileTruck,
    /// A short, wide four-wheeled carrier with a cab in front, under a mobile shield's dome.
    ShieldCarrier,
    /// A long, narrow tracked hull under a self-propelled gun's casemate.
    CasemateHull,
    /// An engineer's tracked hull, longer, with a team-colored gun turret over its right track.
    CombatEngineerHull,
    /// A team-colored twin anti-aircraft gun on a truck's bed.
    TruckAntiAir,
    /// A mobile flak gun's wide round gun tub in team colors, with four barrels and a radar
    /// panel turning at its back.
    FlakTurret,
    /// A battleship's twin-gun turret, drawn on its own so that it turns to its gun's aim: its
    /// drum stands on the middle of its box, which is the hull's, where it sits on the deck.
    NavalTurret,
    /// A builder's beam to its work: a glowing rod along X, stretched from end to end.
    Beam,
    /// Wiring sunk in the floor between structures sharing adjacency: a dark cable along X with
    /// a glowing strip down its top, stretched from end to end.
    Cable,
    /// Where adjacency wiring meets a structure: a small box with a light on top.
    JunctionBox,
    /// One service bench carries both arms along the north edge of the T2 support yard.
    FactoryT2Support,
    /// Four independent tool stations leave an open cross aisle in the T3 support yard.
    FactoryT3Support,
    /// A flight-line service bench with twin receivers and two tools on one edge of the pad.
    AirFactoryT2Support,
    /// Four round tool stations around an open pad, with a raised flight-control booth.
    AirFactoryT3Support,
    /// An outfitting dock with a low stores shed on one pier and two service arms.
    NavalFactoryT2Support,
    /// A heavy fitting-out dock with twin lift towers, four corner arms and an open slip.
    NavalFactoryT3Support,
    /// A torpedo launcher's turret, low on the water: a wide team-colored drum, and two tubes
    /// under a hood.
    TorpedoLauncher,
    /// The T2 torpedo launcher's: a larger drum, with two pods of tubes either side of a cupola
    /// with a sonar mast.
    TorpedoLauncherT2,
    /// The T2 engineer's turntable, carrying two arms side by side, braced into one.
    EngineerT2,
    /// The T3 engineer's turntable, carrying three arms side by side, braced into one.
    EngineerT3,
    /// The T2 transport: a longer body with two pairs of stub wings and four ducted rotors.
    TransportT2,
    /// The T3 transport: a wide cargo body between two spars, with six ducted rotors.
    TransportT3,
    /// The spy plane: a long slender jet with a swept delta wing, two engine nacelles, and
    /// canted fins.
    SpyPlane,
    /// The field rig's upper body, slender where the commander's is broad: a narrow body, a small
    /// head, a mast and dish over its back, a thin tool arm on its left, and a thin gun on its
    /// right.
    FieldRig,
    /// The field rig's legs: a pelvis and two legs with their knees bent back, each on a
    /// three-toed foot pointing the way it walks.
    FieldRigLegs,
    /// The T2 radar: two huts, a taller mast, and two antennas crossing, turning together.
    RadarT2,
    /// The T2 sonar: a float with three outrigger pontoons on booms, and a taller mast.
    SonarT2,
    /// The T3 sonar: a broad octagonal float with four outrigger pontoons, a ring of hydrophone
    /// booms, and twin masts with pulsing rings either side of a central dome.
    SonarT3,
    /// The T2 point defense's turret: wider, with armored cheeks and two barrels.
    PointDefenseT2,
    /// The T3 artillery's gun, on its emplacement's turntable: a sloped casemate between braces,
    /// and a long barrel laid low, with recoil cylinders and a muzzle brake.
    ArtilleryGunT3,
    /// The T3 shield generator: the T2's column, ringed by four emitter pylons with lit tips.
    ShieldGeneratorT3,
    /// The T3 mass fabricator: a core on a slab, between four cooling fins in an X.
    FabricatorT3,
    /// The T3 artillery's emplacement, filling its four by four footprint: a slab ringed by
    /// sloped revetments, bunkers at its corners, ammunition rails, and a turntable for the gun.
    ArtilleryEmplacement,
    /// The mobile flak's hull, a half-track, long and narrow, with outriggers either side at
    /// mid-length: wheels, a hood, and a cab at the front, and tracks under a bed behind.
    FlakHull,
    /// What the T1 anti-air gun stands on: a pedestal on four splayed legs, a cross from above
    /// where a point defense is a ring. Each kind of defense has a mount of its own, so that
    /// they are told apart by more than their guns.
    AntiAirMount,
    /// The T2 point defense's mount: the point defense's ring, with a bastion at each corner.
    PointDefenseBaseT2,
    /// The flak cannon's mount: a square pit walled on all four sides, with the gun in the middle.
    FlakPit,
    /// The SAM launcher's mount: a hub with a broad outrigger to each side, a plus from above.
    SamOutriggers,
    /// The T3 heavy point defense's mount: an eight-sided bunker under the ring, buttressed on
    /// each side.
    HeavyDefenseBase,
    /// The T2 artillery's mount: a square bastion buttressed at its corners, with
    /// shells stacked either side.
    ArtilleryPad,
    /// A laser cannon's turret, drawn on its own so that it turns to its aim, as a
    /// `NavalTurret` is: a drum under a housing, with a long ribbed emitter in place of barrels.
    LaserTurret,
    /// An artillery round, a bomb, or a flak shell in flight: a dark slug along x, the way it
    /// flies, with a narrower nose and a glowing base, where a `Shell` is all glow.
    Round,
    /// A gun's muzzle flash, out along +Y from its muzzle at -Y: a white-hot core in a star of
    /// flame, drawn for a moment as it fires (`render::effects`).
    MuzzleFlash,
    /// A ship's single gun on a drum, drawn on its own so that it turns to aim, as a
    /// `NavalTurret` is: the frigate's, the destroyer's, the cruiser's, and a submarine's deck
    /// gun, each drawn as large as its ship's own.
    DeckGun,
    /// The anti-air gun a ship carries, drawn on its own so that it turns to aim.
    ShipAntiAir,
    /// The SAM rack a ship carries, drawn on its own so that it turns to aim.
    ShipSam,
    /// A ball turret slung under an aircraft's nose, with two barrels: a gunship's or a
    /// transport's guns at the ground, which turn to what they fire at.
    ChinTurret,
    /// A small turret on an aircraft's back with two barrels, drawn on its own so that it turns
    /// to aim: its guns against other aircraft.
    DorsalTurret,
    /// A small gun on a pintle drum, drawn on its own so that it turns to aim: the land scout's
    /// and the combat engineer's.
    PintleGun,
    /// A broadleaf tree: a short trunk under a lumpy, rounded crown.
    Broadleaf,
    /// A palm: a leaning, ringed trunk under a crown of drooping fronds.
    Palm,
    /// A low, rounded bush, no trunk showing.
    Shrub,
    /// A dead tree: a bare trunk with a broken top and a few stubby limbs.
    Snag,
    /// A rounded, weathered boulder.
    Boulder,
    /// A flat, broken slab of stone.
    Slab,
    /// Ground cover (`render::cover`): a tuft of grass blades fanning out from the ground.
    GrassTuft,
    /// Undergrowth (`render::cover`): a low bush of a few leafy lumps, simple enough for a thousand.
    Bush,
    /// A few blades with blossoms on top, in the instance's hull color.
    Flower,
    /// A small stone.
    Pebble,
    /// A clump of reeds standing in the shallows, with dark heads, in the hull color.
    Reed,
    /// One of the four armored sides of a commander's drop pod (`render::planetfall`): a
    /// tapering plate along -y, hinged at its foot, that falls open outward once it lands.
    PodPetal,
    /// The drop pod's nose: a squat cap with a beacon, blown off as the pod opens.
    PodCap,
    /// A gull gliding over the coast (`render::life`): a white body, and long wings bent at the
    /// elbow, their tips in the trim color.
    Gull,
    /// Light from fire, a shot or a spark (`render::effects`): a ball drawn added onto what is
    /// behind it, brightest where it faces the eye and fading to nothing at its rim, so that
    /// overlapping glows run together. Stretched along a shot's flight, a glowing streak.
    Flare,
    /// A ring of light about +X, added over what is behind it as
    /// a `Flare` is: the Survey Directorate's mark in its fire (docs/faction-design.md), round a
    /// round in flight, at a muzzle, in a missile's trail, and opening out of a blast.
    LightRing,
    /// A bar of light along X, turned to face the eye and added over what is behind it
    /// (`fs_streak`): a laser's beam, or a shot's streak, white-hot down its middle in a soft glow of
    /// its color.
    Streak,
    /// The Survey Directorate's missile (`instances::own_missile`): a smooth pod with a ring for a tail.
    SurveyMissile,
    /// The Breakers' Union's missile: two darts side by side, braced together, lit between.
    BreakersMissile,
    /// The Survey Directorate's heavy round, bomb or flak shell: a pearl of light in a band.
    SurveyRound,
    /// The Breakers' Union's: two slugs side by side.
    BreakersRound,
    /// The Survey Directorate's halo (`instances::build_unit_instances`): a thin ring of
    /// survey-white light floating over each of its units, with a tick in the team's color,
    /// turning slowly.
    Halo,
    /// The Survey Directorate's heavy tank (`survey_shape`): a sealed, round-cornered ceramic
    /// slab on gunmetal skirts that hide its tracks, with one band of the team's color.
    SurveyHeavyTankHull,
    /// Its turret: a round-cornered ceramic pod with gold foil down its flanks, a black-glass
    /// array face where a gun sight would be, and a long shrouded gun ringed with collars.
    SurveyHeavyTank,
    /// The Survey Directorate's medium tank hull: a narrower, longer sealed slab than its heavy tank's, on skirts.
    SurveyTankHull,
    /// Its turret: a small round-cornered pod with an array face and a shrouded gun.
    SurveyTank,
    /// The same turret with a laser in place of the gun: a ringed emitter to a lit lens.
    SurveyLaserTank,
    /// The Directorate's walker legs: straight ceramic pillars with gunmetal knee shields and flat feet.
    SurveyBotLegs,
    /// The Directorate's light walker: a sealed pill of a body with an array face and a shrouded arm gun.
    SurveyBot,
    /// The Directorate's heavy walker legs: thick pillars with knee shields on broad feet.
    SurveyHeavyWalkerLegs,
    /// The Directorate's heavy walker: one wide sealed slab with an array face and two shrouded guns.
    SurveyHeavyWalker,
    /// The Directorate's light artillery hull: a small sealed slab on skirts.
    SurveyArtilleryHull,
    /// Its gun: a ceramic cradle pod and a long, thin barrel ringed with collars.
    SurveyArtillery,
    /// The Directorate's mobile anti-air hull: a long, narrow sealed sled on skirts.
    SurveyWheeledHull,
    /// Its guns: twin thin rails either side of a black-glass tracking array.
    SurveyTruckAntiAir,
    /// The Directorate's mobile flak hull: a long sealed slab on skirts.
    SurveyFlakHull,
    /// Its turret: a round ceramic tub, four thin barrels and a fixed black-glass array.
    SurveyFlakTurret,
    /// The Directorate's missile launcher hull: a long, narrow sealed sled.
    SurveyMissileTruck,
    /// Its launcher: a sealed ceramic box with a black-glass lid over the tubes.
    SurveyMissileRack,
    /// The Directorate's mobile shield hull: a short, wide sealed slab.
    SurveyShieldCarrier,
    /// Its emitter: stacked rings of light over a ceramic plinth.
    SurveyShieldEmitter,
    /// The Directorate's mobile heavy artillery hull: a long sealed slab.
    SurveyCasemateHull,
    /// Its gun: a round-cornered ceramic casemate and a very long collared barrel.
    SurveyHeavyArtillery,
    /// The Directorate's grenadier: a wide sealed body under a smooth four-tube launcher pod.
    SurveyGrenadierWalker,
    /// The Directorate's siege walker: a sealed body and one heavy shrouded gun.
    SurveySiegeWalker,
    /// The Directorate's engineer hull: a wide sealed slab on skirts.
    SurveyEngineerHull,
    /// The Directorate's combat engineer hull: a sealed slab behind a ceramic blade.
    SurveyCombatEngineerHull,
    /// The Directorate's land scout: a sealed sled under a turning black-glass array.
    SurveyLandScout,
    /// The Directorate's assault hovercraft hull: a sealed oval on a skirt that glows underneath.
    SurveyHoverHull,
    /// The Directorate's frigate: its hull sealed in ceramic, one smooth deckhouse and an array mast.
    SurveyFrigate,
    /// The Directorate's destroyer: a long, low sealed deckhouse with no funnels, and an array mast.
    SurveyDestroyer,
    /// The Directorate's cruiser: a sealed deckhouse, black-glass radar domes on its sponsons, and an array mast.
    SurveyCruiser,
    /// The Directorate's battleship: one great sealed citadel amidships under a tall array mast.
    SurveyBattleship,
    /// The Directorate's battlecruiser: a raked sealed tower, no funnels, and an array mast.
    SurveyBattlecruiser,
    /// The Directorate's attack submarine: a sealed ceramic hull and a smooth black-glass sail.
    SurveySubmarine,
    /// The Directorate's missile submarine: a sealed hull, a broad gold-foiled missile deck and a black-glass sail.
    SurveyMissileSubmarine,
    /// The Directorate's escort corvette: a sealed oval hull under a halo of shield emitters.
    SurveyEscortCorvette,
    /// The Directorate's torpedo boat: a sealed ceramic wedge with a black-glass canopy.
    SurveyTorpedoBoat,
    /// The Directorate's Fathom, its submarine hunter: a long slim lens body, swept fins, and a
    /// great black-glass sonar dome at its bow.
    SurveyFathom,
    /// The Directorate's Azimuth, its T3 missile battery: a broad sealed oval on skirts, wider
    /// and longer than the missile launcher's, a black-glass cab at its nose.
    SurveyAzimuthHull,
    /// The Azimuth's launcher: two sealed ceramic pods of two missiles each, one volley, on a
    /// low lens turret.
    SurveyAzimuthRack,
    /// The Directorate's Zenith, its missile cruiser: a broad round hull with one volley's eight
    /// cells in a gold ring amidships.
    SurveyZenith,
    /// The Directorate's Sextant, its T3 mobile anti-air: a round hull.
    SurveySextantHull,
    /// One long gun, raised, through a gold ring round its middle.
    SurveySextant,
    /// The Directorate's Plumb, its dive bomber: a teardrop body between two rings that brake its
    /// dive, over one great bomb.
    SurveyPlumb,
    /// The Garrison's Mallet, its assault gun: a short, square-cornered hull, plated all round.
    MalletHull,
    /// A square gun house and one short, very wide barrel.
    Mallet,
    /// The Garrison's Bulwark, its T3 mobile shield: a long, heavy tracked hull of hard-edged
    /// plates, its sides skirted in armor.
    BulwarkHull,
    /// The Bulwark's emitter: a faceted armored pylon braced by four struts under four stacked
    /// rings of light, a tier past the Mobile Shield Generator's three.
    BulwarkEmitter,
    /// The Directorate's commander: one broad sealed egg across its shoulders, team-colored
    /// shoulder lenses, a black-glass array face and no head, its gun flowing out of the right.
    SurveyCommander,
    /// The Directorate commander's three legs, hanging from a broad ring.
    SurveyCommanderLegs,
    /// The Directorate's field rig: a slim spindle hung in a hoop standing on edge.
    SurveyFieldRig,
    /// The Directorate field rig's tripod.
    SurveyFieldRigLegs,
    /// The Directorate's battleship turret: a ceramic drum with the team's band and shrouded guns.
    SurveyNavalTurret,
    /// The Directorate's deck gun: a ceramic drum with the team's band and an array face.
    SurveyDeckGun,
    /// The Directorate's ship anti-air gun, in ceramic.
    SurveyShipAntiAir,
    /// The Directorate's ship SAM rack, in ceramic.
    SurveyShipSam,
    /// The Directorate's laser turret, in ceramic with the team's band.
    SurveyLaserTurret,
    /// The Directorate's interceptor: a blended delta, no tail, a gold visor and a glowing engine slot.
    SurveyAircraft,
    /// The Directorate's air scout: a slim blended body on long straight wings, no tail.
    SurveyScout,
    /// The Directorate's bomber: a broad blended flying wing.
    SurveyBomber,
    /// The Directorate's air superiority fighter: a sharp blended arrowhead, no tail.
    SurveyAirSuperiority,
    /// The Directorate's fighter-bomber: a blended cranked delta.
    SurveyFighterBomber,
    /// The Directorate's torpedo bomber: a blended wing over a slung torpedo.
    SurveyTorpedoBomber,
    /// The Directorate's strategic bomber: a round-bodied jet with a halo for a tailplane.
    SurveyStrategicBomber,
    /// The Directorate's spy plane: a black-glass blended wing.
    SurveySpyPlane,
    /// The Directorate's Gunship, sealed in ceramic where the shared one wears the team's color.
    SurveyGunship,
    /// The Directorate's HeavyGunship, sealed in ceramic where the shared one wears the team's color.
    SurveyHeavyGunship,
    /// The Directorate's Transport, sealed in ceramic where the shared one wears the team's color.
    SurveyTransport,
    /// The Directorate's TransportT2, sealed in ceramic where the shared one wears the team's color.
    SurveyTransportT2,
    /// The Directorate's TransportT3, sealed in ceramic where the shared one wears the team's color.
    SurveyTransportT3,
    /// The Directorate's ChinTurret, sealed in ceramic where the shared one wears the team's color.
    SurveyChinTurret,
    /// The Directorate's DorsalTurret, sealed in ceramic where the shared one wears the team's color.
    SurveyDorsalTurret,
    /// The Directorate's land factory: a floating ceramic disc under one great ring gate.
    SurveyFactory,
    /// The Directorate's T2 land factory: an oval disc under two ring gates and an array mast.
    SurveyFactoryT2,
    /// The Directorate's T3 land factory: a disc under three graduated ring gates.
    SurveyFactoryT3,
    /// The Directorate's T2 land support factory: a disc under one leaning ring gate and a lens pod.
    SurveyFactoryT2Support,
    /// The Directorate's T3 land support factory: a disc under two ring gates and two lens pods.
    SurveyFactoryT3Support,
    /// The Directorate's air factory: a floating disc under a lift ring held up on three pylons.
    SurveyAirFactory,
    /// The Directorate's T2 air factory: a lift ring over its pad, a second ring above, and a lens hangar.
    SurveyAirFactoryT2,
    /// The Directorate's T3 air factory: three stacked lift rings and an array mast.
    SurveyAirFactoryT3,
    /// The Directorate's T2 air support factory: a disc under a low lift ring and a lens pod.
    SurveyAirFactoryT2Support,
    /// The Directorate's T3 air support factory: a disc under a lift ring and four lens pods.
    SurveyAirFactoryT3Support,
    /// The Directorate's dock: two sealed arms either side of the slip, under one ring gate.
    SurveyNavalFactory,
    /// The Directorate's T2 dock: sealed arms under two ring gates and an array mast.
    SurveyNavalFactoryT2,
    /// The Directorate's T3 dock: sealed arms under three graduated ring gates.
    SurveyNavalFactoryT3,
    /// The Directorate's T2 naval support dock: sealed arms under one ring gate and a lens pod.
    SurveyNavalFactoryT2Support,
    /// The Directorate's T3 naval support dock: sealed arms under two ring gates and two lens pods.
    SurveyNavalFactoryT3Support,
    /// The Directorate's extractor: a low open collar round a glowing bore, a tripod over it
    /// holding a gold spindle that turns down into the deposit. Low, open, and turning.
    SurveyExtractor,
    /// The Directorate's T2 extractor: a wider collar, and a ring floating round the spindle.
    SurveyExtractorT2,
    /// The Directorate's T3 extractor: four legs, and two rings floating round the spindle.
    SurveyExtractorT3,
    /// The Directorate's generator: a tall caged column of light under a glowing crown, with one
    /// ring floating round it. Tall, closed, and lit from inside.
    SurveyGenerator,
    /// The Directorate's T2 generator: a thicker column and two rings.
    SurveyGeneratorT2,
    /// The Directorate's T3 generator: the thickest, tallest column in three wide rings.
    SurveyGeneratorT3,
    /// A Directorate structure being raised: a flat ring of light round it, with four ceramic
    /// emitters on its rim that turn about it. Its sites have no scaffolding.
    SurveyRaiseRing,
    /// The Directorate's engineers' turntables, each a lens with as many arms as its tech level.
    SurveyEngineer,
    SurveyEngineerT2,
    SurveyEngineerT3,
    /// The Directorate's light gun, on a small lens.
    SurveyPintleGun,
    /// The Directorate's rig yard: a well of light inside three stacked rings.
    SurveyRigYard,
    /// The Directorate's geothermal plant: one waisted flue over the vent, with gold heat pipes.
    SurveyGeothermalPlant,
    /// The Directorate's fabricator: a disc of light held between two ceramic shells.
    SurveyFabricator,
    /// The Directorate's T3 fabricator: two discs of light between three shells, in four fins.
    SurveyFabricatorT3,
    /// The Directorate's materiel storage: three sealed capsules.
    SurveyStorage,
    /// The Directorate's energy storage: a ring of lit cells about a gold spine.
    SurveyEnergyStorage,
    /// The Directorate's point defense's mount: a floating disc.
    SurveyPointDefenseBase,
    /// Its gun: a lens crowned in the team's color, and one collared barrel.
    SurveyPointDefense,
    /// The T2 point defense's mount, with four small lenses round it.
    SurveyPointDefenseBaseT2,
    /// Its gun: a wider lens and two barrels.
    SurveyPointDefenseT2,
    /// The heavy point defense's mount, a second ring floating over its disc.
    SurveyHeavyDefenseBase,
    /// Its gun: one great barrel through three focusing hoops.
    SurveyHeavyPointDefense,
    /// The Directorate's torpedo launcher: a low lens and two sheathed tubes.
    SurveyTorpedoLauncher,
    /// The T2 torpedo launcher, with four tubes and an array mast.
    SurveyTorpedoLauncherT2,
    /// The Directorate's anti-air turret's mount.
    SurveyAntiAirMount,
    /// Its gun: an array leaning back between two raised rail guns.
    SurveyAntiAirGun,
    /// The Directorate's flak cannon's pit: a lit ring on a disc.
    SurveyFlakPit,
    /// Its gun: four short barrels in a broad lens, before a wide array.
    SurveyFlakGun,
    /// The Directorate's SAM launcher's stand, on three arched legs.
    SurveySamOutriggers,
    /// Its four round tubes, raised together.
    SurveySamLauncher,
    /// The Directorate's artillery installation's pad.
    SurveyArtilleryPad,
    /// Its gun: a thin collared barrel out of a long lens.
    SurveyArtilleryGun,
    /// The Directorate's heavy artillery's emplacement: a lit ring round a black-glass floor.
    SurveyArtilleryEmplacement,
    /// Its gun, longer, with five collars.
    SurveyArtilleryGunT3,
    /// The Directorate's shield generator: a stack of light rings gathering to a point.
    SurveyShieldGenerator,
    /// The heavy shield generator: five rings of light inside four ceramic ribs.
    SurveyShieldGeneratorT3,
    /// The Directorate's tactical missile launcher: one sealed capsule raised in a cradle.
    SurveyMissileLauncher,
    /// The tactical missile defense, every faction's mount on a floating disc.
    SurveyMissileDefense,
    /// The Directorate's strategic silo: a sealed drum whose round lid parts down the middle.
    SurveyNukeSilo,
    /// The Directorate's strategic missile defense: four capped tubes in a floating ring.
    SurveyStrategicInterceptorSilo,
    /// The Directorate's radar: an array of black glass turning on a mast.
    SurveyRadar,
    /// The T2 radar: two arrays turning back to back.
    SurveyRadarT2,
    /// The Directorate's deep scan array: a lit eye inside a turning hoop.
    SurveyDeepScan,
    /// The Directorate's sonar: rings of light down a mast on a round float.
    SurveySonar,
    /// The T2 sonar, with three outer floats.
    SurveySonarT2,
    /// The T3 sonar, with four outer floats and two masts.
    SurveySonarT3,
    /// The Directorate's stealth field: a dome of black glass between ceramic ribs.
    SurveyStealthGenerator,
    /// The Directorate's wall: a smooth ceramic block with a round boss.
    SurveyWall,
    /// The Directorate's airfield: four round pads of black glass about a beacon.
    SurveyAirfield,
    /// The Garrison's siege T4, Rampart's lower part: four track units under hanging plates,
    /// stepped decks, and a bastion for each howitzer, facing the way it drives.
    RampartHull,
    /// Rampart's command citadel, which turns to face its target.
    RampartCitadel,
    /// One of Rampart's six huge howitzers, turning to aim.
    RampartGun,
    /// The Garrison's sea T4: a broad clipper-bowed hull, a stepped tower and tripod mast.
    Dreadnought,
    /// One of Dreadnought's two quadruple turrets.
    DreadnoughtTurret,
    /// The Directorate's sea T4: a trimaran under an arch lit along its inside.
    SurveyMeridian,
    /// One of Meridian's two lasers.
    SurveyMeridianLaser,
    /// The Isobath, the Directorate's T4 walker: a disc of steep terraces, each edged with a
    /// line of light as a chart's depth lines are, up to a crowned eye, with three lasers round it.
    SurveyIsobath,
    /// Its three legs, which fold under it as it wades in (`UnitLook::stoop`).
    SurveyIsobathLegs,
    /// Its laser, on its pad.
    SurveyIsobathLaser,
    /// The Directorate's T4 bomber, Ecliptic: a scythe of a wing about a black sun ringed with
    /// light, which its stick of bombs falls from.
    SurveyEcliptic,
    /// The Bombard's fortress, the Garrison's T4 artillery: a stepped keep of plate between four
    /// bastions, with a turntable on its roof.
    BombardKeep,
    /// Its gun: one square barrel as thick as a house, between two walls of plate.
    BombardGun,
    /// The Isochrone's rings, the Directorate's T4 artillery: three round terraces edged with
    /// light, under a halo as wide as they are.
    SurveyIsochroneRings,
    /// Its gun, a barrel run through great rings that charge it.
    SurveyIsochroneGun,
    /// The Riveter's works, the Breakers' T4 artillery: two halves of a foundry either side of a
    /// trench of light, with four drive columns.
    BreakersRiveterWorks,
    /// Its gun: two rails side by side, clamped into one, over the largest drive core of all.
    BreakersRiveterGun,
    /// The plain concrete footing under a structure's foundation on a slope, down to the ground
    /// on the low side: as tall as it needs, with nothing on it to stretch.
    Footing,
    /// The Breakers' Union's own models (`breakers_shape`), each two halves held apart round a lit
    /// drive core, in place of the shared shape of the same name: the heavy tank's hull, two
    /// tracked sides closed by a plated bow with a lit seam.
    BreakersHeavyTankHull,
    /// Its turret: two cheeks about the core, and a gun of two rails.
    BreakersHeavyTank,
    /// The medium tank's hull, slimmer.
    BreakersTankHull,
    /// The medium tank's and the assault hovercraft's turret.
    BreakersTank,
    /// The assault hovercraft's hull: two pontoons on plates of lift light.
    BreakersHoverHull,
    /// The light artillery's hull: two prongs meeting at the bow.
    BreakersArtilleryHull,
    /// Its long rail gun, raised to fire.
    BreakersArtillery,
    /// The heavy artillery's hull, longer, with spades astern.
    BreakersCasemateHull,
    /// Its rail gun.
    BreakersHeavyArtillery,
    /// The anti-air truck's hull: two crescents on wheels.
    BreakersWheeledHull,
    /// Its pair of raised rail guns.
    BreakersTruckAntiAir,
    /// The flak tank's hull: two broad crescents on tracks.
    BreakersFlakHull,
    /// Its four raised rail guns.
    BreakersFlakTurret,
    /// The missile launcher's long, slim hull.
    BreakersMissileTruck,
    /// Its two boxes of three tubes, either side of the core.
    BreakersMissileRack,
    /// The mobile shield's hull: two crescents about its emitter.
    BreakersShieldCarrier,
    /// Its emitter: a bare ball of light held in four claws.
    BreakersShieldEmitter,
    /// The engineers' hull, blunt and square, with a work deck between.
    BreakersEngineerHull,
    /// The combat engineer's hull, with a blade split down the middle.
    BreakersCombatEngineerHull,
    /// The engineers' turntables, each with as many forked arms as its tech level.
    BreakersEngineer,
    BreakersEngineerT2,
    BreakersEngineerT3,
    /// The land scout: two needles on wheels, with a split dish that turns.
    BreakersLandScout,
    /// The walkers' legs, bent back at the knee, with forked feet.
    BreakersBotLegs,
    /// The light walker: two shoulders and one gun slung between them.
    BreakersBot,
    /// The grenadier, a box of two tubes on each shoulder.
    BreakersGrenadierWalker,
    /// The siege walker, one great gun of four rails over its core.
    BreakersSiegeWalker,
    /// The heavy walker's legs.
    BreakersHeavyWalkerLegs,
    /// The heavy walker: a gun on each shoulder, the core hung between.
    BreakersHeavyWalker,
    /// The Shear's legs, longer and further bent than the other walkers', for its speed.
    BreakersShearLegs,
    /// The Shear: two long blades held out like an open pair of shears, with its gun's rails
    /// down the inside of them.
    BreakersShear,
    /// The Maul's hull, the widest and lowest thing on tracks they have.
    BreakersMaulHull,
    /// Its turret, set well back, with rails as long as the hull.
    BreakersMaul,
    /// The Command Rig, its chest split over its core.
    BreakersCommander,
    /// Its legs.
    BreakersCommanderLegs,
    /// The Field Rig, slender where the Command Rig is broad.
    BreakersFieldRig,
    /// Its legs.
    BreakersFieldRigLegs,
    /// A light gun on a mount, of two rails.
    BreakersPintleGun,
    /// The Breakers' frigate. Each of their ships is one hull split at the bow round its drive line.
    BreakersFrigate,
    /// The destroyer, long and lean.
    BreakersDestroyer,
    /// The cruiser, missile cells down both prongs and radar panels out over its sides.
    BreakersCruiser,
    /// The battleship, the broadest.
    BreakersBattleship,
    /// The battlecruiser, a long needle with a lit spine.
    BreakersBattlecruiser,
    /// The attack submarine, a torpedo tube in each point of its bow.
    BreakersSubmarine,
    /// The missile submarine, two casings either side of a lit keel.
    BreakersMissileSubmarine,
    /// The escort corvette, its shield's emitter held in two claws.
    BreakersEscortCorvette,
    /// The torpedo boat, split almost from end to end.
    BreakersTorpedoBoat,
    /// The Cutter, a raider: a knife of a hull, two swept fins and one gun too big for it.
    BreakersCutter,
    /// The Courser, the Breakers' T4 raider: a great hovercraft of two half hulls closed on
    /// one bow, the largest drive core of any unit lit in the trench between them.
    BreakersCourser,
    /// One of the Courser's four guns, squat and wide.
    BreakersCourserGun,
    /// The Drophammer, a Garrison T4 bot, above its waist, and its one colossal gun.
    Drophammer,
    DrophammerGun,
    /// The Gatehouse, a Garrison T4 bot, above its waist, and one of its two guns.
    Gatehouse,
    GatehouseGun,
    /// The legs of the Garrison's T4 bots.
    GreatWalkerLegs,
    /// The Cleaver, the Breakers' T4 bot, above its waist: two halves parted on its drive core.
    BreakersCleaver,
    /// Its legs.
    BreakersCleaverLegs,
    /// One of its arms, a rail gun as long as its leg.
    BreakersCleaverGun,
    /// The battleship's turret, of two rail guns.
    BreakersNavalTurret,
    /// A deck gun, of one.
    BreakersDeckGun,
    /// A ship's anti-air guns, a pair of raised rail guns.
    BreakersShipAntiAir,
    /// A ship's anti-air missiles, two boxes of two.
    BreakersShipSam,
    /// The battlecruiser's laser, hung between two prongs.
    BreakersLaserTurret,
    /// The interceptor. Each of their aircraft is two booms with the core slung in the open between.
    BreakersAircraft,
    /// The air scout, its radar disc parted down the middle.
    BreakersScout,
    /// The attack bomber, its bomb racked in the open.
    BreakersBomber,
    /// The air superiority fighter, the longest blades.
    BreakersAirSuperiority,
    /// The fighter-bomber.
    BreakersFighterBomber,
    /// The Adze: two booms swept forward either side of the rails it strafes with.
    BreakersAdze,
    /// The torpedo bomber, its torpedo hung between two booms set wide.
    BreakersTorpedoBomber,
    /// The strategic bomber, two fuselages joined by one wing swept forward.
    BreakersStrategicBomber,
    /// The spy plane, a tuning fork.
    BreakersSpyPlane,
    /// The gunship, two slabs of armor under a pair of open rotors.
    BreakersGunship,
    /// The heavy gunship, under two pairs.
    BreakersHeavyGunship,
    /// The transports: open frames with the load hung between two rails.
    BreakersTransport,
    BreakersTransportT2,
    BreakersTransportT3,
    /// The gunships' and transports' gun under the nose.
    BreakersChinTurret,
    /// Their guns against aircraft, on the back.
    BreakersDorsalTurret,
    /// The Breakers' land factories: two wedges along an open bay, and forked cranes over it.
    BreakersFactory,
    BreakersFactoryT2,
    BreakersFactoryT3,
    /// Their support factories, low, with folded tools.
    BreakersFactoryT2Support,
    BreakersFactoryT3Support,
    /// The air factories: a pad across a lit launch line, in the grip of claws.
    BreakersAirFactory,
    BreakersAirFactoryT2,
    BreakersAirFactoryT3,
    BreakersAirFactoryT2Support,
    BreakersAirFactoryT3Support,
    /// The naval factories: two raked piers, and claws over the slip.
    BreakersNavalFactory,
    BreakersNavalFactoryT2,
    BreakersNavalFactoryT3,
    BreakersNavalFactoryT2Support,
    BreakersNavalFactoryT3Support,
    /// The Field Rig's yard, four claws closed over a core.
    BreakersRigYard,
    /// The extractors: two crescents clamped about a bore, their light low in the hole.
    BreakersExtractor,
    BreakersExtractorT2,
    BreakersExtractorT3,
    /// The generators: cores stood on end, lit high.
    BreakersGenerator,
    BreakersGeneratorT2,
    BreakersGeneratorT3,
    /// The geothermal plant, two stacks over a vent.
    BreakersGeothermalPlant,
    /// The fabricators, a great core lying down in clamps.
    BreakersFabricator,
    BreakersFabricatorT3,
    /// The storages: racks of metal, and rows of lit cells.
    BreakersStorage,
    BreakersEnergyStorage,
    /// The point defenses: guns of rails, each in a split ring.
    BreakersPointDefenseBase,
    BreakersPointDefense,
    BreakersPointDefenseBaseT2,
    BreakersPointDefenseT2,
    BreakersHeavyDefenseBase,
    BreakersHeavyPointDefense,
    /// The torpedo launchers, which stand in the point defense's ring.
    BreakersTorpedoLauncher,
    BreakersTorpedoLauncherT2,
    /// The anti-air defenses.
    BreakersAntiAirMount,
    BreakersAntiAirGun,
    BreakersFlakPit,
    BreakersFlakGun,
    BreakersSamOutriggers,
    BreakersSamLauncher,
    /// The artillery installations, rails longer than their plots.
    BreakersArtilleryPad,
    BreakersArtilleryGun,
    BreakersArtilleryEmplacement,
    BreakersArtilleryGunT3,
    /// The shield generators, a ball of shield light in the grip of claws.
    BreakersShieldGenerator,
    BreakersShieldGeneratorT3,
    /// The tactical missile launcher, a missile between two rails.
    BreakersMissileLauncher,
    /// The tactical missile defense, every faction's mount in a split ring.
    BreakersMissileDefense,
    /// The strategic silo, whose two halves part over the shaft.
    BreakersNukeSilo,
    /// The strategic missile defense, four leaning tubes.
    BreakersStrategicInterceptorSilo,
    /// The radars, a dish parted down the middle.
    BreakersRadar,
    BreakersRadarT2,
    /// The deep scan array, a lit eye between two pairs of horns.
    BreakersDeepScan,
    /// The sonars, masts between crescent floats.
    BreakersSonar,
    BreakersSonarT2,
    BreakersSonarT3,
    /// The stealth field generator, two shells all but shut.
    BreakersStealthGenerator,
    /// The wall, of leaning slabs with a dark seam between them.
    BreakersWall,
    /// The airfield, four pads on two half decks.
    BreakersAirfield,
}

impl Shape {
    pub const ALL: [Self; 458] = [
        Self::Cube,
        Self::Commander,
        Self::CommanderLegs,
        Self::Engineer,
        Self::EngineerHull,
        Self::Bot,
        Self::BotLegs,
        Self::HeavyWalkerLegs,
        Self::Tank,
        Self::TankHull,
        Self::Artillery,
        Self::ArtilleryHull,
        Self::Factory,
        Self::Extractor,
        Self::Generator,
        Self::Storage,
        Self::PointDefense,
        Self::PointDefenseBase,
        Self::Shell,
        Self::Missile,
        Self::Wreck,
        Self::Tree,
        Self::Rock,
        Self::ShieldGenerator,
        Self::MissileLauncher,
        Self::MissileDefense,
        Self::NukeSilo,
        Self::StrategicInterceptorSilo,
        Self::Radar,
        Self::StealthGenerator,
        Self::RigYard,
        Self::GeothermalPlant,
        Self::Fabricator,
        Self::Aircraft,
        Self::Bomber,
        Self::AntiAirGun,
        Self::Airfield,
        Self::Gunship,
        Self::StrategicBomber,
        Self::FlakGun,
        Self::SamLauncher,
        Self::ArtilleryGun,
        Self::NavalFactory,
        Self::Frigate,
        Self::Destroyer,
        Self::Cruiser,
        Self::Battleship,
        Self::Battlecruiser,
        Self::Submarine,
        Self::MissileSubmarine,
        Self::EscortCorvette,
        Self::FactoryT2,
        Self::FactoryT3,
        Self::AirFactory,
        Self::AirFactoryT2,
        Self::AirFactoryT3,
        Self::GeneratorT2,
        Self::GeneratorT3,
        Self::ExtractorT2,
        Self::ExtractorT3,
        Self::NavalFactoryT2,
        Self::NavalFactoryT3,
        Self::Scaffold,
        Self::Fireball,
        Self::Smoke,
        Self::Wake,
        Self::Scar,
        Self::AirSuperiority,
        Self::HeavyGunship,
        Self::LandScout,
        Self::GrenadierWalker,
        Self::ShieldEmitter,
        Self::HeavyWalker,
        Self::SiegeWalker,
        Self::TorpedoBoat,
        Self::HeavyPointDefense,
        Self::Wall,
        Self::Transport,
        Self::Scout,
        Self::FighterBomber,
        Self::TorpedoBomber,
        Self::Dome,
        Self::SelectionRing,
        Self::SelectionBox,
        Self::HeavyTankHull,
        Self::HeavyTank,
        Self::HoverHull,
        Self::WheeledHull,
        Self::HeavyArtillery,
        Self::MissileRack,
        Self::EnergyStorage,
        Self::Sonar,
        Self::DeepScan,
        Self::Apron,
        Self::MissileTruck,
        Self::ShieldCarrier,
        Self::CasemateHull,
        Self::CombatEngineerHull,
        Self::TruckAntiAir,
        Self::FlakTurret,
        Self::NavalTurret,
        Self::Beam,
        Self::Cable,
        Self::JunctionBox,
        Self::FactoryT2Support,
        Self::FactoryT3Support,
        Self::AirFactoryT2Support,
        Self::AirFactoryT3Support,
        Self::NavalFactoryT2Support,
        Self::NavalFactoryT3Support,
        Self::TorpedoLauncher,
        Self::TorpedoLauncherT2,
        Self::EngineerT2,
        Self::EngineerT3,
        Self::TransportT2,
        Self::TransportT3,
        Self::SpyPlane,
        Self::FieldRig,
        Self::FieldRigLegs,
        Self::RadarT2,
        Self::SonarT2,
        Self::SonarT3,
        Self::PointDefenseT2,
        Self::ArtilleryGunT3,
        Self::ShieldGeneratorT3,
        Self::FabricatorT3,
        Self::ArtilleryEmplacement,
        Self::FlakHull,
        Self::AntiAirMount,
        Self::PointDefenseBaseT2,
        Self::FlakPit,
        Self::SamOutriggers,
        Self::HeavyDefenseBase,
        Self::ArtilleryPad,
        Self::LaserTurret,
        Self::Round,
        Self::MuzzleFlash,
        Self::DeckGun,
        Self::ShipAntiAir,
        Self::ShipSam,
        Self::ChinTurret,
        Self::DorsalTurret,
        Self::PintleGun,
        Self::Broadleaf,
        Self::Palm,
        Self::Shrub,
        Self::Snag,
        Self::Boulder,
        Self::Slab,
        Self::GrassTuft,
        Self::Bush,
        Self::Flower,
        Self::Pebble,
        Self::Reed,
        Self::PodPetal,
        Self::PodCap,
        Self::Gull,
        Self::Flare,
        Self::LightRing,
        Self::Streak,
        Self::SurveyMissile,
        Self::BreakersMissile,
        Self::SurveyRound,
        Self::BreakersRound,
        Self::Halo,
        Self::SurveyHeavyTankHull,
        Self::SurveyHeavyTank,
        Self::SurveyTankHull,
        Self::SurveyTank,
        Self::SurveyLaserTank,
        Self::SurveyBotLegs,
        Self::SurveyBot,
        Self::SurveyHeavyWalkerLegs,
        Self::SurveyHeavyWalker,
        Self::SurveyArtilleryHull,
        Self::SurveyArtillery,
        Self::SurveyWheeledHull,
        Self::SurveyTruckAntiAir,
        Self::SurveyFlakHull,
        Self::SurveyFlakTurret,
        Self::SurveyMissileTruck,
        Self::SurveyMissileRack,
        Self::SurveyShieldCarrier,
        Self::SurveyShieldEmitter,
        Self::SurveyCasemateHull,
        Self::SurveyHeavyArtillery,
        Self::SurveyGrenadierWalker,
        Self::SurveySiegeWalker,
        Self::SurveyEngineerHull,
        Self::SurveyCombatEngineerHull,
        Self::SurveyLandScout,
        Self::SurveyHoverHull,
        Self::SurveyFrigate,
        Self::SurveyDestroyer,
        Self::SurveyCruiser,
        Self::SurveyBattleship,
        Self::SurveyBattlecruiser,
        Self::SurveySubmarine,
        Self::SurveyMissileSubmarine,
        Self::SurveyEscortCorvette,
        Self::SurveyTorpedoBoat,
        Self::SurveyFathom,
        Self::SurveyAzimuthHull,
        Self::SurveyAzimuthRack,
        Self::SurveyZenith,
        Self::SurveySextantHull,
        Self::SurveySextant,
        Self::SurveyPlumb,
        Self::MalletHull,
        Self::Mallet,
        Self::BulwarkHull,
        Self::BulwarkEmitter,
        Self::SurveyCommander,
        Self::SurveyCommanderLegs,
        Self::SurveyFieldRig,
        Self::SurveyFieldRigLegs,
        Self::SurveyNavalTurret,
        Self::SurveyDeckGun,
        Self::SurveyShipAntiAir,
        Self::SurveyShipSam,
        Self::SurveyLaserTurret,
        Self::SurveyAircraft,
        Self::SurveyScout,
        Self::SurveyBomber,
        Self::SurveyAirSuperiority,
        Self::SurveyFighterBomber,
        Self::SurveyTorpedoBomber,
        Self::SurveyStrategicBomber,
        Self::SurveySpyPlane,
        Self::SurveyGunship,
        Self::SurveyHeavyGunship,
        Self::SurveyTransport,
        Self::SurveyTransportT2,
        Self::SurveyTransportT3,
        Self::SurveyChinTurret,
        Self::SurveyDorsalTurret,
        Self::SurveyFactory,
        Self::SurveyFactoryT2,
        Self::SurveyFactoryT3,
        Self::SurveyFactoryT2Support,
        Self::SurveyFactoryT3Support,
        Self::SurveyAirFactory,
        Self::SurveyAirFactoryT2,
        Self::SurveyAirFactoryT3,
        Self::SurveyAirFactoryT2Support,
        Self::SurveyAirFactoryT3Support,
        Self::SurveyNavalFactory,
        Self::SurveyNavalFactoryT2,
        Self::SurveyNavalFactoryT3,
        Self::SurveyNavalFactoryT2Support,
        Self::SurveyNavalFactoryT3Support,
        Self::SurveyExtractor,
        Self::SurveyExtractorT2,
        Self::SurveyExtractorT3,
        Self::SurveyGenerator,
        Self::SurveyGeneratorT2,
        Self::SurveyGeneratorT3,
        Self::SurveyRaiseRing,
        Self::SurveyEngineer,
        Self::SurveyEngineerT2,
        Self::SurveyEngineerT3,
        Self::SurveyPintleGun,
        Self::SurveyRigYard,
        Self::SurveyGeothermalPlant,
        Self::SurveyFabricator,
        Self::SurveyFabricatorT3,
        Self::SurveyStorage,
        Self::SurveyEnergyStorage,
        Self::SurveyPointDefenseBase,
        Self::SurveyPointDefense,
        Self::SurveyPointDefenseBaseT2,
        Self::SurveyPointDefenseT2,
        Self::SurveyHeavyDefenseBase,
        Self::SurveyHeavyPointDefense,
        Self::SurveyTorpedoLauncher,
        Self::SurveyTorpedoLauncherT2,
        Self::SurveyAntiAirMount,
        Self::SurveyAntiAirGun,
        Self::SurveyFlakPit,
        Self::SurveyFlakGun,
        Self::SurveySamOutriggers,
        Self::SurveySamLauncher,
        Self::SurveyArtilleryPad,
        Self::SurveyArtilleryGun,
        Self::SurveyArtilleryEmplacement,
        Self::SurveyArtilleryGunT3,
        Self::SurveyShieldGenerator,
        Self::SurveyShieldGeneratorT3,
        Self::SurveyMissileLauncher,
        Self::SurveyMissileDefense,
        Self::SurveyNukeSilo,
        Self::SurveyStrategicInterceptorSilo,
        Self::SurveyRadar,
        Self::SurveyRadarT2,
        Self::SurveyDeepScan,
        Self::SurveySonar,
        Self::SurveySonarT2,
        Self::SurveySonarT3,
        Self::SurveyStealthGenerator,
        Self::SurveyWall,
        Self::SurveyAirfield,
        Self::RampartHull,
        Self::RampartCitadel,
        Self::RampartGun,
        Self::Dreadnought,
        Self::DreadnoughtTurret,
        Self::SurveyMeridian,
        Self::SurveyMeridianLaser,
        Self::SurveyIsobath,
        Self::SurveyIsobathLegs,
        Self::SurveyIsobathLaser,
        Self::SurveyEcliptic,
        Self::BombardKeep,
        Self::BombardGun,
        Self::SurveyIsochroneRings,
        Self::SurveyIsochroneGun,
        Self::BreakersRiveterWorks,
        Self::BreakersRiveterGun,
        Self::Footing,
        Self::BreakersHeavyTankHull,
        Self::BreakersHeavyTank,
        Self::BreakersTankHull,
        Self::BreakersTank,
        Self::BreakersHoverHull,
        Self::BreakersArtilleryHull,
        Self::BreakersArtillery,
        Self::BreakersCasemateHull,
        Self::BreakersHeavyArtillery,
        Self::BreakersWheeledHull,
        Self::BreakersTruckAntiAir,
        Self::BreakersFlakHull,
        Self::BreakersFlakTurret,
        Self::BreakersMissileTruck,
        Self::BreakersMissileRack,
        Self::BreakersShieldCarrier,
        Self::BreakersShieldEmitter,
        Self::BreakersEngineerHull,
        Self::BreakersCombatEngineerHull,
        Self::BreakersEngineer,
        Self::BreakersEngineerT2,
        Self::BreakersEngineerT3,
        Self::BreakersLandScout,
        Self::BreakersBotLegs,
        Self::BreakersBot,
        Self::BreakersGrenadierWalker,
        Self::BreakersSiegeWalker,
        Self::BreakersHeavyWalkerLegs,
        Self::BreakersHeavyWalker,
        Self::BreakersShearLegs,
        Self::BreakersShear,
        Self::BreakersMaulHull,
        Self::BreakersMaul,
        Self::BreakersCommander,
        Self::BreakersCommanderLegs,
        Self::BreakersFieldRig,
        Self::BreakersFieldRigLegs,
        Self::BreakersPintleGun,
        Self::BreakersFrigate,
        Self::BreakersDestroyer,
        Self::BreakersCruiser,
        Self::BreakersBattleship,
        Self::BreakersBattlecruiser,
        Self::BreakersSubmarine,
        Self::BreakersMissileSubmarine,
        Self::BreakersEscortCorvette,
        Self::BreakersTorpedoBoat,
        Self::BreakersCutter,
        Self::BreakersCourser,
        Self::BreakersCourserGun,
        Self::Drophammer,
        Self::DrophammerGun,
        Self::Gatehouse,
        Self::GatehouseGun,
        Self::GreatWalkerLegs,
        Self::BreakersCleaver,
        Self::BreakersCleaverLegs,
        Self::BreakersCleaverGun,
        Self::BreakersNavalTurret,
        Self::BreakersDeckGun,
        Self::BreakersShipAntiAir,
        Self::BreakersShipSam,
        Self::BreakersLaserTurret,
        Self::BreakersAircraft,
        Self::BreakersScout,
        Self::BreakersBomber,
        Self::BreakersAirSuperiority,
        Self::BreakersFighterBomber,
        Self::BreakersAdze,
        Self::BreakersTorpedoBomber,
        Self::BreakersStrategicBomber,
        Self::BreakersSpyPlane,
        Self::BreakersGunship,
        Self::BreakersHeavyGunship,
        Self::BreakersTransport,
        Self::BreakersTransportT2,
        Self::BreakersTransportT3,
        Self::BreakersChinTurret,
        Self::BreakersDorsalTurret,
        Self::BreakersFactory,
        Self::BreakersFactoryT2,
        Self::BreakersFactoryT3,
        Self::BreakersFactoryT2Support,
        Self::BreakersFactoryT3Support,
        Self::BreakersAirFactory,
        Self::BreakersAirFactoryT2,
        Self::BreakersAirFactoryT3,
        Self::BreakersAirFactoryT2Support,
        Self::BreakersAirFactoryT3Support,
        Self::BreakersNavalFactory,
        Self::BreakersNavalFactoryT2,
        Self::BreakersNavalFactoryT3,
        Self::BreakersNavalFactoryT2Support,
        Self::BreakersNavalFactoryT3Support,
        Self::BreakersRigYard,
        Self::BreakersExtractor,
        Self::BreakersExtractorT2,
        Self::BreakersExtractorT3,
        Self::BreakersGenerator,
        Self::BreakersGeneratorT2,
        Self::BreakersGeneratorT3,
        Self::BreakersGeothermalPlant,
        Self::BreakersFabricator,
        Self::BreakersFabricatorT3,
        Self::BreakersStorage,
        Self::BreakersEnergyStorage,
        Self::BreakersPointDefenseBase,
        Self::BreakersPointDefense,
        Self::BreakersPointDefenseBaseT2,
        Self::BreakersPointDefenseT2,
        Self::BreakersHeavyDefenseBase,
        Self::BreakersHeavyPointDefense,
        Self::BreakersTorpedoLauncher,
        Self::BreakersTorpedoLauncherT2,
        Self::BreakersAntiAirMount,
        Self::BreakersAntiAirGun,
        Self::BreakersFlakPit,
        Self::BreakersFlakGun,
        Self::BreakersSamOutriggers,
        Self::BreakersSamLauncher,
        Self::BreakersArtilleryPad,
        Self::BreakersArtilleryGun,
        Self::BreakersArtilleryEmplacement,
        Self::BreakersArtilleryGunT3,
        Self::BreakersShieldGenerator,
        Self::BreakersShieldGeneratorT3,
        Self::BreakersMissileLauncher,
        Self::BreakersMissileDefense,
        Self::BreakersNukeSilo,
        Self::BreakersStrategicInterceptorSilo,
        Self::BreakersRadar,
        Self::BreakersRadarT2,
        Self::BreakersDeepScan,
        Self::BreakersSonar,
        Self::BreakersSonarT2,
        Self::BreakersSonarT3,
        Self::BreakersStealthGenerator,
        Self::BreakersWall,
        Self::BreakersAirfield,
    ];
    pub const COUNT: usize = Self::ALL.len();

    /// A fixed-wing aircraft's main wing. From above, sweep tells the role: fighters' wings
    /// sweep well back, bombers' are nearly straight, and the fighter-bomber's are between. The
    /// strategic bomber, a heavy jet, sweeps back too, on wings far longer than a fighter's.
    pub fn main_wing(self) -> Option<Wing> {
        let wing = |root_x, tip_x, root_chord, tip_chord, half_thickness, z| Some(Wing { root_x, tip_x, root_chord, tip_chord, half_thickness, z });
        match self {
            Self::Aircraft => wing(0.07, 0.5, [-0.42, 0.18], [-0.42, -0.3], [0.025, 0.006], -0.01),
            Self::AirSuperiority => wing(0.06, 0.36, [-0.46, 0.1], [-0.46, -0.38], [0.022, 0.006], 0.0),
            Self::FighterBomber => wing(0.08, 0.47, [-0.3, 0.14], [-0.2, -0.07], [0.022, 0.006], -0.01),
            Self::Bomber => wing(0.12, 0.5, [-0.06, 0.2], [0.0, 0.14], [0.03, 0.008], 0.02),
            Self::TorpedoBomber => wing(0.05, 0.5, [-0.06, 0.12], [-0.03, 0.07], [0.025, 0.008], 0.03),
            Self::StrategicBomber => wing(0.05, 0.5, [-0.05, 0.22], [-0.17, -0.07], [0.026, 0.008], 0.022),
            // The Breakers' sweep forward as far as the others' sweep back.
            Self::BreakersAircraft => wing(0.09, 0.5, [-0.4, -0.12], [0.14, 0.26], [0.02, 0.006], -0.005),
            Self::BreakersAirSuperiority => wing(0.11, 0.42, [-0.42, -0.08], [0.07, 0.2], [0.02, 0.006], 0.0),
            Self::BreakersFighterBomber => wing(0.12, 0.48, [-0.3, 0.03], [0.02, 0.19], [0.022, 0.006], -0.01),
            Self::BreakersAdze => wing(0.17, 0.5, [-0.4, 0.04], [0.06, 0.23], [0.03, 0.008], 0.0),
            Self::BreakersBomber => wing(0.16, 0.5, [-0.08, 0.18], [-0.02, 0.14], [0.028, 0.008], 0.02),
            Self::BreakersTorpedoBomber => wing(0.17, 0.5, [-0.06, 0.12], [-0.03, 0.09], [0.022, 0.008], 0.01),
            Self::BreakersStrategicBomber => wing(0.14, 0.5, [-0.22, 0.03], [0.1, 0.21], [0.028, 0.008], 0.0),
            _ => None,
        }
    }

    /// Whether the shape throws a shadow on the ground. Markers, see-through domes, and shells
    /// too small to see do not.
    pub const fn casts_shadow(self) -> bool {
        !matches!(
            self,
            Self::Dome
                | Self::SelectionRing
                | Self::SelectionBox
                | Self::Shell
                | Self::Round
                | Self::Fireball
                | Self::MuzzleFlash
                | Self::Smoke
                | Self::Wake
                | Self::Scar
                | Self::GrassTuft
                | Self::Bush
                | Self::Flower
                | Self::Pebble
                | Self::Reed
                | Self::Gull
                | Self::Flare
                | Self::LightRing
                | Self::Streak
                | Self::SurveyRound
                | Self::BreakersRound
                | Self::Halo
                | Self::SurveyRaiseRing
                | Self::Apron
                | Self::Footing
                | Self::Beam
                | Self::Cable
        )
    }

    /// How the shape weathers (`motion::WEAR_SHIFT`, `fs_unit`): not at all for nature,
    /// effects, markers and shots; panel seams only for aircraft and ships' guns; seams with
    /// dust and mud up the lower hull for land units and structures; seams with a dark band
    /// and rust streaks at the waterline for ships.
    pub const fn wear(self) -> u32 {
        match self {
            Self::Cube
            | Self::Shell
            | Self::Missile
            | Self::Wreck
            | Self::Tree
            | Self::Rock
            | Self::Scaffold
            | Self::SurveyRaiseRing
            | Self::Fireball
            | Self::Smoke
            | Self::Wake
            | Self::Scar
            | Self::Dome
            | Self::SelectionRing
            | Self::SelectionBox
            | Self::Apron
            | Self::Footing
            | Self::Beam
            | Self::Cable
            | Self::Round
            | Self::MuzzleFlash
            | Self::Broadleaf
            | Self::Palm
            | Self::Shrub
            | Self::Snag
            | Self::Boulder
            | Self::Slab
            | Self::GrassTuft
            | Self::Bush
            | Self::Flower
            | Self::Pebble
            | Self::Reed
            | Self::Gull
            | Self::Flare
            | Self::LightRing
            | Self::Streak
            | Self::SurveyMissile
            | Self::BreakersMissile
            | Self::SurveyRound
            | Self::BreakersRound
            | Self::Halo => wear::NONE,
            Self::Aircraft
            | Self::Bomber
            | Self::Gunship
            | Self::StrategicBomber
            | Self::AirSuperiority
            | Self::HeavyGunship
            | Self::Transport
            | Self::TransportT2
            | Self::TransportT3
            | Self::Scout
            | Self::FighterBomber
            | Self::TorpedoBomber
            | Self::SpyPlane
            | Self::ChinTurret
            | Self::DorsalTurret
            | Self::NavalTurret
            | Self::DeckGun
            | Self::ShipAntiAir
            | Self::ShipSam
            | Self::SurveyNavalTurret
            | Self::SurveyDeckGun
            | Self::SurveyAircraft
            | Self::SurveyScout
            | Self::SurveyBomber
            | Self::SurveyAirSuperiority
            | Self::SurveyFighterBomber
            | Self::SurveyPlumb
            | Self::SurveyTorpedoBomber
            | Self::SurveyStrategicBomber
            | Self::SurveyEcliptic
            | Self::SurveySpyPlane
            | Self::SurveyGunship
            | Self::SurveyHeavyGunship
            | Self::SurveyTransport
            | Self::SurveyTransportT2
            | Self::SurveyTransportT3
            | Self::SurveyChinTurret
            | Self::SurveyDorsalTurret
            | Self::SurveyShipAntiAir
            | Self::SurveyShipSam
            | Self::BreakersNavalTurret
            | Self::BreakersDeckGun
            | Self::BreakersShipAntiAir
            | Self::BreakersShipSam
            | Self::BreakersAircraft
            | Self::BreakersScout
            | Self::BreakersBomber
            | Self::BreakersAirSuperiority
            | Self::BreakersFighterBomber
            | Self::BreakersAdze
            | Self::BreakersTorpedoBomber
            | Self::BreakersStrategicBomber
            | Self::BreakersSpyPlane
            | Self::BreakersGunship
            | Self::BreakersHeavyGunship
            | Self::BreakersTransport
            | Self::BreakersTransportT2
            | Self::BreakersTransportT3
            | Self::BreakersChinTurret
            | Self::BreakersDorsalTurret => wear::SEAMS,
            _ if self.leaves_wake() => wear::SEA,
            _ => wear::GROUND,
        }
    }

    /// Whether it is a stone lying on the ground.
    pub const fn is_stone(self) -> bool {
        matches!(self, Self::Rock | Self::Boulder | Self::Slab | Self::Pebble)
    }

    /// Whether it grew or lies there, rather than having been made.
    pub const fn is_nature(self) -> bool {
        self.is_stone()
            || matches!(self, Self::Tree | Self::Broadleaf | Self::Palm | Self::Shrub | Self::Snag | Self::GrassTuft | Self::Bush | Self::Flower | Self::Reed | Self::Gull | Self::Smoke | Self::Flare | Self::Fireball | Self::Dome)
    }

    /// Whether its action is how far open its doors are, rather than recoil or work: the
    /// strategic missile silo's, which open for each launch.
    pub const fn has_doors(self) -> bool {
        matches!(self, Self::NukeSilo | Self::SurveyNukeSilo | Self::BreakersNukeSilo)
    }

    /// Where smoke or steam leaves a structure's stacks and towers, in its shape's own space,
    /// with how wide the opening is, as a share of the shape's width: a factory's stacks smoke
    /// while it builds, and a power plant's cooling towers steam all the time.
    pub const fn vents(self) -> &'static [Vent] {
        const fn smoke(x: f32, y: f32, z: f32, radius: f32) -> Vent {
            Vent { at: [x, y, z], radius, steam: false }
        }
        const fn steam(x: f32, y: f32, z: f32, radius: f32) -> Vent {
            Vent { at: [x, y, z], radius, steam: true }
        }
        const FACTORY: &[Vent] = &[smoke(-0.36, 0.43, 0.42, 0.04)];
        const FACTORY_T2: &[Vent] = &[smoke(-0.38, 0.42, 0.48, 0.045), smoke(0.38, 0.42, 0.48, 0.045)];
        const GENERATOR: &[Vent] = &[steam(0.24, 0.0, 0.47, 0.17)];
        const GENERATOR_T2: &[Vent] = &[steam(-0.25, 0.0, 0.5, 0.18), steam(0.25, 0.0, 0.5, 0.18)];
        const GENERATOR_T3: &[Vent] = &[
            steam(-0.33, -0.33, 0.15, 0.06),
            steam(0.33, -0.33, 0.15, 0.06),
            steam(-0.33, 0.33, 0.15, 0.06),
            steam(0.33, 0.33, 0.15, 0.06),
        ];
        const GEOTHERMAL_PLANT: &[Vent] = &[steam(-0.22, -0.15, 0.5, 0.06), steam(0.22, -0.15, 0.5, 0.06), steam(0.0, 0.25, 0.5, 0.06)];
        const SURVEY_GEOTHERMAL_PLANT: &[Vent] = &[steam(0.0, 0.0, 0.47, 0.14)];
        const BREAKERS_GEOTHERMAL_PLANT: &[Vent] = &[steam(-0.29, -0.02, 0.5, 0.06), steam(0.29, -0.02, 0.5, 0.06)];
        match self {
            Self::Factory => FACTORY,
            Self::FactoryT2 => FACTORY_T2,
            Self::Generator => GENERATOR,
            Self::GeneratorT2 => GENERATOR_T2,
            Self::GeneratorT3 => GENERATOR_T3,
            Self::GeothermalPlant => GEOTHERMAL_PLANT,
            Self::SurveyGeothermalPlant => SURVEY_GEOTHERMAL_PLANT,
            Self::BreakersGeothermalPlant => BREAKERS_GEOTHERMAL_PLANT,
            _ => &[],
        }
    }

    /// How many turns a second the shape's spinning parts make, if it has any.
    pub const fn spin_rate(self) -> Option<f32> {
        match self {
            Self::Gunship | Self::SurveyGunship | Self::BreakersGunship => Some(2.2),
            Self::Transport | Self::TransportT2 | Self::SurveyTransport | Self::SurveyTransportT2 | Self::BreakersTransport | Self::BreakersTransportT2 => Some(1.8),
            Self::TransportT3 | Self::SurveyTransportT3 | Self::BreakersTransportT3 => Some(1.5),
            Self::HeavyGunship | Self::SurveyHeavyGunship | Self::BreakersHeavyGunship => Some(1.7),
            Self::Radar | Self::RadarT2 | Self::SurveyRadar | Self::SurveyRadarT2 | Self::BreakersRadar | Self::BreakersRadarT2 => Some(0.25),
            Self::AirFactoryT3 => Some(0.3),
            // Cranes run along their rails and back while a factory builds.
            Self::FactoryT2 | Self::BreakersFactoryT2 => Some(0.07),
            Self::FactoryT3 | Self::BreakersFactoryT3 => Some(0.09),
            Self::LandScout | Self::SurveyLandScout | Self::BreakersLandScout => Some(0.6),
            Self::FlakTurret => Some(0.5),
            // The extractor's pump nods as it works.
            Self::Extractor => Some(0.35),
            // A Directorate halo sweeps round once in eight seconds, as an instrument scanning.
            Self::Halo => Some(0.125),
            // A Directorate or a Breakers' extractor's spindle bores steadily; a generator's rings turn slowly.
            Self::SurveyExtractor | Self::SurveyExtractorT2 | Self::SurveyExtractorT3 | Self::BreakersExtractor | Self::BreakersExtractorT2 | Self::BreakersExtractorT3 => Some(0.4),
            Self::SurveyGenerator | Self::SurveyGeneratorT2 | Self::SurveyGeneratorT3 => Some(0.15),
            Self::DeepScan | Self::SurveyDeepScan => Some(0.08),
            // The emitters round a rising Directorate structure circle it (`RAISE_RING_TURNS`).
            Self::SurveyRaiseRing => Some(0.2),
            _ => None,
        }
    }

    /// For a factory, how high the floor of its bay is, as a share of its height: where what it
    /// builds stands while it is built. A dock builds ships afloat, at its foot.
    pub const fn bay_floor(self) -> Option<f32> {
        match self {
            Self::Factory | Self::FactoryT2 | Self::FactoryT3 | Self::FactoryT2Support | Self::FactoryT3Support => Some(0.06),
            Self::SurveyFactory | Self::SurveyFactoryT2 | Self::SurveyFactoryT3 | Self::SurveyFactoryT2Support | Self::SurveyFactoryT3Support => Some(0.06),
            Self::BreakersFactory | Self::BreakersFactoryT2 | Self::BreakersFactoryT3 | Self::BreakersFactoryT2Support | Self::BreakersFactoryT3Support => Some(0.06),
            Self::AirFactory | Self::AirFactoryT2 | Self::AirFactoryT3 | Self::AirFactoryT2Support | Self::AirFactoryT3Support => Some(0.07),
            Self::SurveyAirFactory | Self::SurveyAirFactoryT2 | Self::SurveyAirFactoryT3 | Self::SurveyAirFactoryT2Support | Self::SurveyAirFactoryT3Support => Some(0.07),
            Self::BreakersAirFactory | Self::BreakersAirFactoryT2 | Self::BreakersAirFactoryT3 | Self::BreakersAirFactoryT2Support | Self::BreakersAirFactoryT3Support => Some(0.07),
            Self::NavalFactory | Self::NavalFactoryT2 | Self::NavalFactoryT3 | Self::NavalFactoryT2Support | Self::NavalFactoryT3Support => Some(0.0),
            Self::SurveyNavalFactory | Self::SurveyNavalFactoryT2 | Self::SurveyNavalFactoryT3 | Self::SurveyNavalFactoryT2Support | Self::SurveyNavalFactoryT3Support => Some(0.0),
            Self::BreakersNavalFactory | Self::BreakersNavalFactoryT2 | Self::BreakersNavalFactoryT3 | Self::BreakersNavalFactoryT2Support | Self::BreakersNavalFactoryT3Support => Some(0.0),
            _ => None,
        }
    }

    /// Whether units drive over the ends of the shape's floor: a land factory's
    /// (`Blueprint::apron_cells`).
    pub const fn has_aprons(self) -> bool {
        matches!(
            self,
            Self::Factory | Self::FactoryT2 | Self::FactoryT3 | Self::FactoryT2Support | Self::FactoryT3Support
                | Self::SurveyFactory | Self::SurveyFactoryT2 | Self::SurveyFactoryT3 | Self::SurveyFactoryT2Support | Self::SurveyFactoryT3Support
                | Self::BreakersFactory | Self::BreakersFactoryT2 | Self::BreakersFactoryT3 | Self::BreakersFactoryT2Support | Self::BreakersFactoryT3Support
        )
    }

    /// Whether the shape is a hull that leaves a wake behind it on the water.
    pub const fn leaves_wake(self) -> bool {
        matches!(
            self,
            Self::Frigate | Self::Destroyer | Self::Cruiser | Self::Battleship | Self::Battlecruiser | Self::Submarine | Self::MissileSubmarine | Self::EscortCorvette | Self::TorpedoBoat
                | Self::SurveyFrigate | Self::SurveyDestroyer | Self::SurveyCruiser | Self::SurveyBattleship | Self::SurveyBattlecruiser | Self::SurveySubmarine | Self::SurveyMissileSubmarine | Self::SurveyEscortCorvette | Self::SurveyTorpedoBoat | Self::SurveyFathom | Self::SurveyZenith
                | Self::Dreadnought | Self::SurveyMeridian
                | Self::BreakersFrigate | Self::BreakersDestroyer | Self::BreakersCruiser | Self::BreakersBattleship | Self::BreakersBattlecruiser | Self::BreakersSubmarine | Self::BreakersMissileSubmarine | Self::BreakersEscortCorvette | Self::BreakersTorpedoBoat | Self::BreakersCutter
        )
    }

    /// Whether the shape runs on tracks, and leaves their marks on the ground behind it.
    pub const fn leaves_tracks(self) -> bool {
        matches!(self, Self::TankHull | Self::HeavyTankHull | Self::MalletHull | Self::BulwarkHull | Self::RampartHull | Self::SurveyAzimuthHull | Self::SurveySextantHull | Self::SurveyHeavyTankHull | Self::SurveyTankHull | Self::SurveyArtilleryHull | Self::SurveyEngineerHull | Self::SurveyCasemateHull | Self::SurveyCombatEngineerHull | Self::SurveyFlakHull | Self::ArtilleryHull | Self::EngineerHull | Self::CasemateHull | Self::CombatEngineerHull | Self::FlakHull
            | Self::BreakersHeavyTankHull | Self::BreakersMaulHull | Self::BreakersTankHull | Self::BreakersArtilleryHull | Self::BreakersCasemateHull | Self::BreakersFlakHull | Self::BreakersShieldCarrier | Self::BreakersEngineerHull | Self::BreakersCombatEngineerHull)
    }

    /// Whether the shape is a pair of legs, which swing as the unit walks.
    pub const fn walks(self) -> bool {
        matches!(self, Self::CommanderLegs | Self::BotLegs | Self::HeavyWalkerLegs | Self::FieldRigLegs | Self::SurveyBotLegs | Self::SurveyHeavyWalkerLegs | Self::SurveyCommanderLegs | Self::SurveyFieldRigLegs | Self::SurveyIsobathLegs
            | Self::BreakersBotLegs | Self::BreakersHeavyWalkerLegs | Self::BreakersShearLegs | Self::GreatWalkerLegs | Self::BreakersCleaverLegs | Self::BreakersCommanderLegs | Self::BreakersFieldRigLegs)
    }

    /// Whether the shape is a rig's three or four legs, spread wide, which lean from the knee or
    /// hip with their feet level (`motion::TROT`).
    pub const fn trots(self) -> bool {
        matches!(self, Self::BreakersCommanderLegs | Self::BreakersFieldRigLegs | Self::SurveyCommanderLegs | Self::SurveyFieldRigLegs | Self::SurveyIsobathLegs)
    }

    /// Whether the shape is the legs of one of the Survey Directorate's rigs or its Isobath, whose
    /// ring or hoop is there in place of the halo its other units carry.
    pub const fn rings(self) -> bool {
        matches!(self, Self::SurveyCommanderLegs | Self::SurveyFieldRigLegs | Self::SurveyIsobathLegs)
    }

    /// How long a walker's legs are, from hip to sole, as a share of its size: its stride is
    /// as long as a planted foot sweeps under it (`stride_share`).
    pub const fn leg_length(self) -> f32 {
        match self {
            Self::CommanderLegs | Self::FieldRigLegs => 0.38,
            Self::SurveyCommanderLegs => 0.48,
            Self::SurveyFieldRigLegs => 0.44,
            Self::SurveyIsobathLegs => 0.38,
            Self::BreakersCleaverLegs => 0.42 * CLEAVER_SHARE,
            Self::GreatWalkerLegs => 0.44 * GREAT_WALKER_SHARE,
            // From the knee, for legs that step from there.
            Self::BreakersCommanderLegs => 0.52,
            Self::BreakersFieldRigLegs => 0.74,
            _ => 0.45,
        }
    }

    /// A walker's stride, as a share of its size: two sweeps of a planted foot, from `SWING_ANGLE`
    /// ahead of its hip to as far behind, which the shader's gait keeps it on the ground for.
    /// The shape a faction draws in place of a shared one (`instances::style`): the Survey
    /// Directorate's own models, where it has them.
    pub const fn survey_shape(self) -> Self {
        match self {
            Self::HeavyTankHull => Self::SurveyHeavyTankHull,
            Self::HeavyTank => Self::SurveyHeavyTank,
            Self::TankHull => Self::SurveyTankHull,
            Self::Tank => Self::SurveyTank,
            Self::BotLegs => Self::SurveyBotLegs,
            Self::Bot => Self::SurveyBot,
            Self::HeavyWalkerLegs => Self::SurveyHeavyWalkerLegs,
            Self::HeavyWalker => Self::SurveyHeavyWalker,
            Self::ArtilleryHull => Self::SurveyArtilleryHull,
            Self::Artillery => Self::SurveyArtillery,
            Self::WheeledHull => Self::SurveyWheeledHull,
            Self::TruckAntiAir => Self::SurveyTruckAntiAir,
            Self::FlakHull => Self::SurveyFlakHull,
            Self::FlakTurret => Self::SurveyFlakTurret,
            Self::MissileTruck => Self::SurveyMissileTruck,
            Self::MissileRack => Self::SurveyMissileRack,
            Self::ShieldCarrier => Self::SurveyShieldCarrier,
            Self::ShieldEmitter => Self::SurveyShieldEmitter,
            Self::CasemateHull => Self::SurveyCasemateHull,
            Self::HeavyArtillery => Self::SurveyHeavyArtillery,
            Self::GrenadierWalker => Self::SurveyGrenadierWalker,
            Self::SiegeWalker => Self::SurveySiegeWalker,
            Self::EngineerHull => Self::SurveyEngineerHull,
            Self::CombatEngineerHull => Self::SurveyCombatEngineerHull,
            Self::LandScout => Self::SurveyLandScout,
            Self::HoverHull => Self::SurveyHoverHull,
            Self::Frigate => Self::SurveyFrigate,
            Self::Destroyer => Self::SurveyDestroyer,
            Self::Cruiser => Self::SurveyCruiser,
            Self::Battleship => Self::SurveyBattleship,
            Self::Battlecruiser => Self::SurveyBattlecruiser,
            Self::Submarine => Self::SurveySubmarine,
            Self::MissileSubmarine => Self::SurveyMissileSubmarine,
            Self::EscortCorvette => Self::SurveyEscortCorvette,
            Self::TorpedoBoat => Self::SurveyTorpedoBoat,
            Self::Commander => Self::SurveyCommander,
            Self::CommanderLegs => Self::SurveyCommanderLegs,
            Self::FieldRig => Self::SurveyFieldRig,
            Self::FieldRigLegs => Self::SurveyFieldRigLegs,
            Self::NavalTurret => Self::SurveyNavalTurret,
            Self::DeckGun => Self::SurveyDeckGun,
            Self::ShipAntiAir => Self::SurveyShipAntiAir,
            Self::ShipSam => Self::SurveyShipSam,
            Self::LaserTurret => Self::SurveyLaserTurret,
            Self::Aircraft => Self::SurveyAircraft,
            Self::Scout => Self::SurveyScout,
            Self::Bomber => Self::SurveyBomber,
            Self::AirSuperiority => Self::SurveyAirSuperiority,
            Self::FighterBomber => Self::SurveyFighterBomber,
            Self::TorpedoBomber => Self::SurveyTorpedoBomber,
            Self::StrategicBomber => Self::SurveyStrategicBomber,
            Self::SpyPlane => Self::SurveySpyPlane,
            Self::Gunship => Self::SurveyGunship,
            Self::HeavyGunship => Self::SurveyHeavyGunship,
            Self::Transport => Self::SurveyTransport,
            Self::TransportT2 => Self::SurveyTransportT2,
            Self::TransportT3 => Self::SurveyTransportT3,
            Self::ChinTurret => Self::SurveyChinTurret,
            Self::DorsalTurret => Self::SurveyDorsalTurret,
            Self::Factory => Self::SurveyFactory,
            Self::FactoryT2 => Self::SurveyFactoryT2,
            Self::FactoryT3 => Self::SurveyFactoryT3,
            Self::FactoryT2Support => Self::SurveyFactoryT2Support,
            Self::FactoryT3Support => Self::SurveyFactoryT3Support,
            Self::AirFactory => Self::SurveyAirFactory,
            Self::AirFactoryT2 => Self::SurveyAirFactoryT2,
            Self::AirFactoryT3 => Self::SurveyAirFactoryT3,
            Self::AirFactoryT2Support => Self::SurveyAirFactoryT2Support,
            Self::AirFactoryT3Support => Self::SurveyAirFactoryT3Support,
            Self::NavalFactory => Self::SurveyNavalFactory,
            Self::NavalFactoryT2 => Self::SurveyNavalFactoryT2,
            Self::NavalFactoryT3 => Self::SurveyNavalFactoryT3,
            Self::NavalFactoryT2Support => Self::SurveyNavalFactoryT2Support,
            Self::NavalFactoryT3Support => Self::SurveyNavalFactoryT3Support,
            Self::Extractor => Self::SurveyExtractor,
            Self::ExtractorT2 => Self::SurveyExtractorT2,
            Self::ExtractorT3 => Self::SurveyExtractorT3,
            Self::Generator => Self::SurveyGenerator,
            Self::GeneratorT2 => Self::SurveyGeneratorT2,
            Self::GeneratorT3 => Self::SurveyGeneratorT3,
            Self::Engineer => Self::SurveyEngineer,
            Self::EngineerT2 => Self::SurveyEngineerT2,
            Self::EngineerT3 => Self::SurveyEngineerT3,
            Self::PintleGun => Self::SurveyPintleGun,
            Self::RigYard => Self::SurveyRigYard,
            Self::GeothermalPlant => Self::SurveyGeothermalPlant,
            Self::Fabricator => Self::SurveyFabricator,
            Self::FabricatorT3 => Self::SurveyFabricatorT3,
            Self::Storage => Self::SurveyStorage,
            Self::EnergyStorage => Self::SurveyEnergyStorage,
            Self::PointDefenseBase => Self::SurveyPointDefenseBase,
            Self::PointDefense => Self::SurveyPointDefense,
            Self::PointDefenseBaseT2 => Self::SurveyPointDefenseBaseT2,
            Self::PointDefenseT2 => Self::SurveyPointDefenseT2,
            Self::HeavyDefenseBase => Self::SurveyHeavyDefenseBase,
            Self::HeavyPointDefense => Self::SurveyHeavyPointDefense,
            Self::TorpedoLauncher => Self::SurveyTorpedoLauncher,
            Self::TorpedoLauncherT2 => Self::SurveyTorpedoLauncherT2,
            Self::AntiAirMount => Self::SurveyAntiAirMount,
            Self::AntiAirGun => Self::SurveyAntiAirGun,
            Self::FlakPit => Self::SurveyFlakPit,
            Self::FlakGun => Self::SurveyFlakGun,
            Self::SamOutriggers => Self::SurveySamOutriggers,
            Self::SamLauncher => Self::SurveySamLauncher,
            Self::ArtilleryPad => Self::SurveyArtilleryPad,
            Self::ArtilleryGun => Self::SurveyArtilleryGun,
            Self::ArtilleryEmplacement => Self::SurveyArtilleryEmplacement,
            Self::ArtilleryGunT3 => Self::SurveyArtilleryGunT3,
            Self::ShieldGenerator => Self::SurveyShieldGenerator,
            Self::ShieldGeneratorT3 => Self::SurveyShieldGeneratorT3,
            Self::MissileLauncher => Self::SurveyMissileLauncher,
            Self::MissileDefense => Self::SurveyMissileDefense,
            Self::NukeSilo => Self::SurveyNukeSilo,
            Self::StrategicInterceptorSilo => Self::SurveyStrategicInterceptorSilo,
            Self::Radar => Self::SurveyRadar,
            Self::RadarT2 => Self::SurveyRadarT2,
            Self::DeepScan => Self::SurveyDeepScan,
            Self::Sonar => Self::SurveySonar,
            Self::SonarT2 => Self::SurveySonarT2,
            Self::SonarT3 => Self::SurveySonarT3,
            Self::StealthGenerator => Self::SurveyStealthGenerator,
            Self::Wall => Self::SurveyWall,
            Self::Airfield => Self::SurveyAirfield,
            other => other,
        }
    }

    /// The shape the Breakers' Union draws in place of a shared one: its own models, where it
    /// has them.
    pub const fn breakers_shape(self) -> Self {
        match self {
            Self::HeavyTankHull => Self::BreakersHeavyTankHull,
            Self::HeavyTank => Self::BreakersHeavyTank,
            Self::TankHull => Self::BreakersTankHull,
            Self::Tank => Self::BreakersTank,
            Self::HoverHull => Self::BreakersHoverHull,
            Self::ArtilleryHull => Self::BreakersArtilleryHull,
            Self::Artillery => Self::BreakersArtillery,
            Self::CasemateHull => Self::BreakersCasemateHull,
            Self::HeavyArtillery => Self::BreakersHeavyArtillery,
            Self::WheeledHull => Self::BreakersWheeledHull,
            Self::TruckAntiAir => Self::BreakersTruckAntiAir,
            Self::FlakHull => Self::BreakersFlakHull,
            Self::FlakTurret => Self::BreakersFlakTurret,
            Self::MissileTruck => Self::BreakersMissileTruck,
            Self::MissileRack => Self::BreakersMissileRack,
            Self::ShieldCarrier => Self::BreakersShieldCarrier,
            Self::ShieldEmitter => Self::BreakersShieldEmitter,
            Self::EngineerHull => Self::BreakersEngineerHull,
            Self::CombatEngineerHull => Self::BreakersCombatEngineerHull,
            Self::Engineer => Self::BreakersEngineer,
            Self::EngineerT2 => Self::BreakersEngineerT2,
            Self::EngineerT3 => Self::BreakersEngineerT3,
            Self::LandScout => Self::BreakersLandScout,
            Self::BotLegs => Self::BreakersBotLegs,
            Self::Bot => Self::BreakersBot,
            Self::GrenadierWalker => Self::BreakersGrenadierWalker,
            Self::SiegeWalker => Self::BreakersSiegeWalker,
            Self::HeavyWalkerLegs => Self::BreakersHeavyWalkerLegs,
            Self::HeavyWalker => Self::BreakersHeavyWalker,
            Self::Commander => Self::BreakersCommander,
            Self::CommanderLegs => Self::BreakersCommanderLegs,
            Self::FieldRig => Self::BreakersFieldRig,
            Self::FieldRigLegs => Self::BreakersFieldRigLegs,
            Self::PintleGun => Self::BreakersPintleGun,
            Self::Frigate => Self::BreakersFrigate,
            Self::Destroyer => Self::BreakersDestroyer,
            Self::Cruiser => Self::BreakersCruiser,
            Self::Battleship => Self::BreakersBattleship,
            Self::Battlecruiser => Self::BreakersBattlecruiser,
            Self::Submarine => Self::BreakersSubmarine,
            Self::MissileSubmarine => Self::BreakersMissileSubmarine,
            Self::EscortCorvette => Self::BreakersEscortCorvette,
            Self::TorpedoBoat => Self::BreakersTorpedoBoat,
            Self::NavalTurret => Self::BreakersNavalTurret,
            Self::DeckGun => Self::BreakersDeckGun,
            Self::ShipAntiAir => Self::BreakersShipAntiAir,
            Self::ShipSam => Self::BreakersShipSam,
            Self::LaserTurret => Self::BreakersLaserTurret,
            Self::Aircraft => Self::BreakersAircraft,
            Self::Scout => Self::BreakersScout,
            Self::Bomber => Self::BreakersBomber,
            Self::AirSuperiority => Self::BreakersAirSuperiority,
            Self::FighterBomber => Self::BreakersFighterBomber,
            Self::TorpedoBomber => Self::BreakersTorpedoBomber,
            Self::StrategicBomber => Self::BreakersStrategicBomber,
            Self::SpyPlane => Self::BreakersSpyPlane,
            Self::Gunship => Self::BreakersGunship,
            Self::HeavyGunship => Self::BreakersHeavyGunship,
            Self::Transport => Self::BreakersTransport,
            Self::TransportT2 => Self::BreakersTransportT2,
            Self::TransportT3 => Self::BreakersTransportT3,
            Self::ChinTurret => Self::BreakersChinTurret,
            Self::DorsalTurret => Self::BreakersDorsalTurret,
            Self::Factory => Self::BreakersFactory,
            Self::FactoryT2 => Self::BreakersFactoryT2,
            Self::FactoryT3 => Self::BreakersFactoryT3,
            Self::FactoryT2Support => Self::BreakersFactoryT2Support,
            Self::FactoryT3Support => Self::BreakersFactoryT3Support,
            Self::AirFactory => Self::BreakersAirFactory,
            Self::AirFactoryT2 => Self::BreakersAirFactoryT2,
            Self::AirFactoryT3 => Self::BreakersAirFactoryT3,
            Self::AirFactoryT2Support => Self::BreakersAirFactoryT2Support,
            Self::AirFactoryT3Support => Self::BreakersAirFactoryT3Support,
            Self::NavalFactory => Self::BreakersNavalFactory,
            Self::NavalFactoryT2 => Self::BreakersNavalFactoryT2,
            Self::NavalFactoryT3 => Self::BreakersNavalFactoryT3,
            Self::NavalFactoryT2Support => Self::BreakersNavalFactoryT2Support,
            Self::NavalFactoryT3Support => Self::BreakersNavalFactoryT3Support,
            Self::RigYard => Self::BreakersRigYard,
            Self::Extractor => Self::BreakersExtractor,
            Self::ExtractorT2 => Self::BreakersExtractorT2,
            Self::ExtractorT3 => Self::BreakersExtractorT3,
            Self::Generator => Self::BreakersGenerator,
            Self::GeneratorT2 => Self::BreakersGeneratorT2,
            Self::GeneratorT3 => Self::BreakersGeneratorT3,
            Self::GeothermalPlant => Self::BreakersGeothermalPlant,
            Self::Fabricator => Self::BreakersFabricator,
            Self::FabricatorT3 => Self::BreakersFabricatorT3,
            Self::Storage => Self::BreakersStorage,
            Self::EnergyStorage => Self::BreakersEnergyStorage,
            Self::PointDefenseBase => Self::BreakersPointDefenseBase,
            Self::PointDefense => Self::BreakersPointDefense,
            Self::PointDefenseBaseT2 => Self::BreakersPointDefenseBaseT2,
            Self::PointDefenseT2 => Self::BreakersPointDefenseT2,
            Self::HeavyDefenseBase => Self::BreakersHeavyDefenseBase,
            Self::HeavyPointDefense => Self::BreakersHeavyPointDefense,
            Self::TorpedoLauncher => Self::BreakersTorpedoLauncher,
            Self::TorpedoLauncherT2 => Self::BreakersTorpedoLauncherT2,
            Self::AntiAirMount => Self::BreakersAntiAirMount,
            Self::AntiAirGun => Self::BreakersAntiAirGun,
            Self::FlakPit => Self::BreakersFlakPit,
            Self::FlakGun => Self::BreakersFlakGun,
            Self::SamOutriggers => Self::BreakersSamOutriggers,
            Self::SamLauncher => Self::BreakersSamLauncher,
            Self::ArtilleryPad => Self::BreakersArtilleryPad,
            Self::ArtilleryGun => Self::BreakersArtilleryGun,
            Self::ArtilleryEmplacement => Self::BreakersArtilleryEmplacement,
            Self::ArtilleryGunT3 => Self::BreakersArtilleryGunT3,
            Self::ShieldGenerator => Self::BreakersShieldGenerator,
            Self::ShieldGeneratorT3 => Self::BreakersShieldGeneratorT3,
            Self::MissileLauncher => Self::BreakersMissileLauncher,
            Self::MissileDefense => Self::BreakersMissileDefense,
            Self::NukeSilo => Self::BreakersNukeSilo,
            Self::StrategicInterceptorSilo => Self::BreakersStrategicInterceptorSilo,
            Self::Radar => Self::BreakersRadar,
            Self::RadarT2 => Self::BreakersRadarT2,
            Self::DeepScan => Self::BreakersDeepScan,
            Self::Sonar => Self::BreakersSonar,
            Self::SonarT2 => Self::BreakersSonarT2,
            Self::SonarT3 => Self::BreakersSonarT3,
            Self::StealthGenerator => Self::BreakersStealthGenerator,
            Self::Wall => Self::BreakersWall,
            Self::Airfield => Self::BreakersAirfield,
            other => other,
        }
    }

    /// Whether the shape is a laser's turret, whose beam leaves its lens and which flashes as
    /// its own laser fires.
    pub const fn is_laser_turret(self) -> bool {
        matches!(self, Self::LaserTurret | Self::SurveyLaserTurret | Self::SurveyMeridianLaser | Self::SurveyIsobathLaser | Self::BreakersLaserTurret)
    }

    pub fn stride_share(self) -> f32 {
        4.0 * self.leg_length() * SWING_ANGLE.sin() * if self.trots() { TROT_REACH } else { 1.0 }
    }
}

/// What a part of a shape is made of, which decides its color.
#[repr(u32)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Material {
    /// The team's color, and the instance's only color for shapes that are not painted.
    #[default]
    Trim = 0,
    /// The body: grey armor, colored a little by what the unit is.
    Hull = 1,
    /// Dark gunmetal, for guns, tracks, legs, and masts.
    Metal = 2,
    /// Lit from inside: engines, emitters, and cores. Never shaded.
    Glow = 3,
    /// Recessed armor: the body's color darkened, for hatches, vents, and panel insets.
    Panel = 4,
    /// Cockpit canopies, bridge windows, and vision slits: dark, tinted, and shiny.
    Glass = 5,
    /// Fire: lit from inside as glow is, but white-hot where it faces the eye and deep red at its
    /// rim, churning, so that a fireball reads as a billow rather than a flat disc.
    Fire = 6,
}

/// A pair of wings, as `MeshBuilder::wings` draws them: from `root_x` out to `tip_x` either
/// side, each chord `[trailing edge, leading edge]` along Y.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Wing {
    pub root_x: f32,
    pub tip_x: f32,
    pub root_chord: [f32; 2],
    pub tip_chord: [f32; 2],
    pub half_thickness: [f32; 2],
    pub z: f32,
}

impl Wing {
    /// How far back the leading edge sweeps from straight across, in degrees.
    pub fn sweep_degrees(&self) -> f32 {
        (self.root_chord[1] - self.tip_chord[1]).atan2(self.tip_x - self.root_x).to_degrees()
    }
}

impl Material {
    pub const ALL: [Self; 6] = [Self::Trim, Self::Hull, Self::Metal, Self::Glow, Self::Panel, Self::Glass];
}

/// How a part moves, as flags above a vertex's material. Each moves about the vertex's pivot,
/// driven by the instance's phase (the hull color's last byte) or action (the glow's last byte).
/// An engineer's arms, in its shape's own space: how far apart side by side, where each turns at
/// its shoulder and its elbow, and the tip of the tool at its end that its beam leaves from, as
/// (forward, up). The shader's `ENGINEER_SHOULDER` matches.
pub const ENGINEER_ARM_SPACING: f32 = 0.12;
pub const ENGINEER_SHOULDER: [f32; 2] = [-0.12, 0.06];
pub const ENGINEER_ELBOW: [f32; 2] = [0.12, 0.36];
pub const ENGINEER_TOOL_TIP: [f32; 2] = [0.38, 0.18];
/// How far an engineer's arm is folded when stowed, in radians, at the shoulder (back over its
/// hull) and at the elbow (the forearm folded down along the upper arm). The shader's match.
pub const ENGINEER_FOLD: [f32; 2] = [1.75, -1.85];

/// Where the tip of the tool on the end of each of an engineer's `arms` arms is, in its shape's
/// own space, with its arms reached out by `reach`, from 0 for stowed to 1, as the shader folds them.
pub fn engineer_tool_tips(arms: usize, reach: f32) -> impl Iterator<Item = [f32; 3]> {
    let fold = 1.0 - reach.clamp(0.0, 1.0);
    let turn = |point: [f32; 2], pivot: [f32; 2], angle: f32| {
        let (sin, cos) = angle.sin_cos();
        let arm = [point[0] - pivot[0], point[1] - pivot[1]];
        [pivot[0] + arm[0] * cos - arm[1] * sin, pivot[1] + arm[0] * sin + arm[1] * cos]
    };
    let tip = turn(turn(ENGINEER_TOOL_TIP, ENGINEER_ELBOW, fold * ENGINEER_FOLD[1]), ENGINEER_SHOULDER, fold * ENGINEER_FOLD[0]);
    (0..arms).map(move |index| [(index as f32 - (arms as f32 - 1.0) * 0.5) * ENGINEER_ARM_SPACING, tip[0], tip[1]])
}

/// Where a commander's or a field rig's build beam leaves it, in its shape's own space: the
/// emitter on its left arm, or at the end of the Garrison field rig's boom. None for other shapes.
pub const fn rig_tool_tip(shape: Shape) -> Option<[f32; 3]> {
    match shape {
        Shape::Commander => Some([-0.37, 0.34, -0.02]),
        Shape::SurveyCommander => Some([-0.37, 0.36, 0.05]),
        Shape::BreakersCommander => Some([-0.38, 0.4, 0.1]),
        Shape::FieldRig => Some([-0.13, 0.43, 0.24]),
        Shape::SurveyFieldRig => Some([-0.31, 0.38, 0.14]),
        Shape::BreakersFieldRig => Some([-0.2, 0.42, 0.13]),
        _ => None,
    }
}

/// How far a leg swings either way of straight down, in radians: the shader's match.
pub const SWING_ANGLE: f32 = 0.45;
/// How high a foot lifts at the middle of its swing forward, as a share of its leg, and how
/// much less of that its hip and thigh lift: the shader's match.
pub const FOOT_LIFT: f32 = 0.22;
/// How far a foot of three or four sweeps, as a share of one of two: the shader's match.
pub const TROT_REACH: f32 = 0.7;

pub mod motion {
    /// Turns about the vertical line through the pivot, once per phase.
    pub const SPIN: u32 = 1 << 8;
    /// A leg, swinging about the hip at the pivot, forward on one side as it goes back on the
    /// other, through one stride per phase.
    pub const SWING: u32 = 1 << 9;
    /// A gun barrel, kicked back along -Y as it fires, by the action.
    pub const RECOIL: u32 = 1 << 10;
    /// A muzzle flash, which shows about the pivot only just after firing.
    pub const FLASH: u32 = 1 << 11;
    /// Glows fully only while the unit is at work, and dimly when idle.
    pub const PULSE: u32 = 1 << 12;
    /// A door leaf, slid by the action, from shut at 0 to its pivot's offset at 1: for a door,
    /// the pivot is the way it slides and how far, not a point.
    pub const DOOR: u32 = 1 << 13;
    /// An engineer's upper arm, folded back about its shoulder, the pivot, by one less the
    /// instance's reach: stowed at 0, reached out at 1.
    pub const ARM: u32 = 1 << 14;
    /// An engineer's forearm, folded about its elbow, the pivot, and then with the upper arm
    /// about the shoulder (`ENGINEER_SHOULDER`), by one less the instance's reach.
    pub const FOREARM: u32 = 1 << 15;
    /// A track or a wheel, its links or tread crawling along the shape's length by how far its
    /// side of the vehicle has driven (`render::ride`): the left side's (x below 0) or the right's.
    pub const TREAD: u32 = 1 << 16;
    /// A tree or bush, bending with the wind from its foot, the pivot: the higher up, the
    /// further, in the gusts the grass shows (`vs_unit`).
    pub const SWAY: u32 = 1 << 17;
    /// How far up the two bits sit that hold how the shape weathers (`Shape::wear`).
    pub const WEAR_SHIFT: u32 = 18;
    /// A crane or hoist, run along its rails while the structure works and back again, through
    /// one trip out and back per phase: the pivot is the way it runs and how far.
    pub const SLIDE: u32 = 1 << 20;
    /// Bare stone, which the shader breaks up into weathered blocks.
    pub const STONE: u32 = 1 << 21;
    /// With `SWING`, one leg of three or four: it steps with the one across the corner from it (a
    /// third, behind on the middle, with the left), and leans from its top, the pivot, with its
    /// foot level, rather than turning about the hip.
    pub const TROT: u32 = 1 << 22;
    /// Fine detail (`MeshBuilder::detail`), left out of the middle model whatever its size and paint.
    pub const DETAIL: u32 = 1 << 23;
    /// The bits that hold the material.
    pub const MATERIAL_MASK: u32 = 0xff;
    /// How far up the top byte holds how open the vertex is to the sky: 255 for nothing in
    /// the way, less where other parts of the shape, or the ground, crowd it.
    pub const OPENNESS_SHIFT: u32 = 24;
}

/// How much of the length they are written in a land factory's walls take up, so that they end
/// with the half of its floor between its aprons.
const BETWEEN_APRONS: f32 = 0.56;

/// How far the tier 2 factory's bridge crane, and the tier 3 factory's hoists, run along their
/// rails while the factory builds, as a share of its width (`motion::SLIDE`).
const FACTORY_T2_CRANE_RUN: f32 = 0.42;
const FACTORY_T3_HOIST_RUN: f32 = 0.24;

/// A stack or a cooling tower's mouth on a structure (`Shape::vents`): where it is, in the
/// shape's own space, how wide, as a share of the shape's width, and whether it sends up steam
/// all the time or smoke only while the structure works.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Vent {
    pub at: [f32; 3],
    pub radius: f32,
    pub steam: bool,
}

/// How a shape weathers, in the two bits at `motion::WEAR_SHIFT`: the shader's match.
pub mod wear {
    pub const NONE: u32 = 0;
    pub const GROUND: u32 = 1;
    pub const SEA: u32 = 2;
    pub const SEAMS: u32 = 3;
}

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct MeshVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// A `Material` in the low byte, with any `motion` flags above it.
    pub material: u32,
    /// The point a moving part moves about.
    pub pivot: [f32; 3],
    /// Where the vertex is across its flat face, either way: 0 in the middle, and all the way
    /// out (`EDGE`) on a hard edge, which the shader rounds off to catch the light. A soft edge,
    /// where a round part's faces run into one another, stays at 0 (`mark_edges`).
    pub edge: [i16; 2],
}

/// `MeshVertex::edge` on a hard edge: 1 as the shader reads it.
pub const EDGE: i16 = i16::MAX;

/// How far a face's corners must reach from its middle, as a share of the shape's size, for its
/// hard edges to be marked if it has other than four.
const BEVEL_LEAST: f32 = 0.07;

/// Where a shot leaves a shape: the tip of a barrel, or the mouth of a launcher, in the shape's
/// own box. Drawing only: the simulation fires from the top of its unit, and a shot is drawn
/// leaving its muzzle instead (`render::instances`), with a flash and smoke there
/// (`render::effects`).
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Muzzle {
    pub at: [f32; 3],
    /// What its barrel turns about as it is raised (`motion::RECOIL`'s pivot): the muzzle
    /// itself, for one that is not raised.
    pub hinge: [f32; 3],
    /// How wide its bore is, as a share of the box, which sizes its flash.
    pub bore: f32,
    /// Which of its unit's weapons fires from it: 0 for the main one, then the extra ones.
    pub weapon: u8,
}

impl Muzzle {
    /// How steeply it points as modeled, in radians of the shape's own space: zero for level.
    pub fn modeled_pitch(&self) -> f32 {
        let (along, up) = (self.at[1] - self.hinge[1], self.at[2] - self.hinge[2]);
        if along.abs() + up.abs() < 1e-6 {
            0.0
        } else {
            up.atan2(along.max(1e-6))
        }
    }

    /// Where it is with its barrel raised by `pitch` radians about its hinge, as the shader
    /// raises it (`animate`, for `motion::RECOIL`).
    pub fn raised(&self, pitch: f32) -> [f32; 3] {
        let (sin, cos) = pitch.sin_cos();
        let (along, up) = (self.at[1] - self.hinge[1], self.at[2] - self.hinge[2]);
        [
            self.at[0],
            self.hinge[1] + along * cos - up * sin,
            self.hinge[2] + along * sin + up * cos,
        ]
    }
}

/// Draws `shape` with `mesh`. Each has a function of its own, by faction and kind.
/// The Cleaver's models are written with its chest and legs a box tall between them, and its fins
/// and guns past that: each is shrunk to fit its own box by so much, the body about its feet, and
/// its look (`unit_look`) draws them as much larger.
pub(super) const CLEAVER_SHARE: f32 = 0.86;
pub(super) const CLEAVER_GUN_SHARE: f32 = 0.6;
pub(super) const GREAT_WALKER_SHARE: f32 = 0.8;
pub(super) const GREAT_WALKER_GUN_SHARE: f32 = 0.55;
const CLEAVER_FEET: [f32; 3] = [0.0, 0.0, -0.5];

/// The T2 artillery's guns are written in their pads' own measure, a plot to a unit, and reach well past
/// it: each is squeezed into its box, along and up, by as much as its look draws it larger
/// (`UnitLook::gun_reach`).
pub(super) const T2_ARTILLERY_REACH: f32 = 2.4;
const T2_ARTILLERY_SQUEEZE: [f32; 3] = [1.0, 1.0 / T2_ARTILLERY_REACH, 1.0 / T2_ARTILLERY_REACH];
/// The T2 and T3 point defenses' guns, the same way: all three tiers share a plot's size, so the
/// bigger ones grow up and forward instead.
pub(super) const T2_POINT_DEFENSE_REACH: f32 = 1.7;
const T2_POINT_DEFENSE_SQUEEZE: [f32; 3] = [1.0, 1.0 / T2_POINT_DEFENSE_REACH, 1.0 / T2_POINT_DEFENSE_REACH];
pub(super) const HEAVY_POINT_DEFENSE_REACH: f32 = 2.2;
const HEAVY_POINT_DEFENSE_SQUEEZE: [f32; 3] = [1.0, 1.0 / HEAVY_POINT_DEFENSE_REACH, 1.0 / HEAVY_POINT_DEFENSE_REACH];

fn build_shape(shape: Shape, mesh: &mut MeshBuilder) {
    match shape {
        Shape::Cube => scenery::cube(mesh),
        Shape::Commander => garrison::land::commander(mesh),
        Shape::CommanderLegs => garrison::land::commander_legs(mesh),
        Shape::EngineerHull => garrison::land::engineer_hull(mesh),
        Shape::Engineer => garrison::land::engineer(mesh),
        Shape::Bot => garrison::land::bot(mesh),
        Shape::BotLegs => garrison::land::bot_legs(mesh),
        Shape::HeavyWalkerLegs => garrison::land::heavy_walker_legs(mesh),
        Shape::TankHull => garrison::land::tank_hull(mesh),
        Shape::Tank => garrison::land::tank(mesh),
        Shape::HeavyTankHull => garrison::land::heavy_tank_hull(mesh),
        Shape::HeavyTank => garrison::land::heavy_tank(mesh),
        Shape::HoverHull => garrison::land::hover_hull(mesh),
        Shape::WheeledHull => garrison::land::wheeled_hull(mesh),
        Shape::HeavyArtillery => garrison::land::heavy_artillery(mesh),
        Shape::MissileRack => garrison::land::missile_rack(mesh),
        Shape::ArtilleryHull => garrison::land::artillery_hull(mesh),
        Shape::Artillery => garrison::land::artillery(mesh),
        Shape::Factory => garrison::structures::factory(mesh),
        Shape::Extractor => garrison::structures::extractor(mesh),
        Shape::Generator => garrison::structures::generator(mesh),
        Shape::EnergyStorage => garrison::structures::energy_storage(mesh),
        Shape::Sonar => garrison::structures::sonar(mesh),
        Shape::DeepScan => garrison::structures::deep_scan(mesh),
        Shape::RampartHull => garrison::land::rampart_hull(mesh),
        Shape::RampartCitadel => garrison::land::rampart_citadel(mesh),
        Shape::RampartGun => garrison::land::rampart_gun(mesh),
        Shape::Dreadnought => garrison::ships::dreadnought(mesh),
        Shape::DreadnoughtTurret => garrison::ships::dreadnought_turret(mesh),
        Shape::SurveyMeridian => directorate::land::meridian(mesh),
        Shape::SurveyMeridianLaser => directorate::land::meridian_laser(mesh),
        Shape::SurveyIsobath => directorate::land::isobath(mesh),
        Shape::SurveyIsobathLegs => directorate::land::isobath_legs(mesh),
        Shape::SurveyIsobathLaser => directorate::land::isobath_laser(mesh),
        Shape::BombardKeep => garrison::structures::bombard_keep(mesh),
        Shape::BombardGun => mesh.raised(0.1, garrison::structures::bombard_gun),
        Shape::SurveyIsochroneRings => directorate::structures::isochrone_rings(mesh),
        Shape::SurveyIsochroneGun => mesh.raised(0.07, directorate::structures::isochrone_gun),
        Shape::BreakersRiveterWorks => breakers::structures::riveter_works(mesh),
        Shape::BreakersRiveterGun => mesh.raised(0.115, breakers::structures::riveter_gun),
        Shape::BreakersHeavyTankHull => breakers::land::heavy_tank_hull(mesh),
        Shape::BreakersHeavyTank => breakers::land::heavy_tank(mesh),
        Shape::BreakersTankHull => breakers::land::tank_hull(mesh),
        Shape::BreakersTank => breakers::land::tank(mesh),
        Shape::BreakersHoverHull => breakers::land::hover_hull(mesh),
        Shape::BreakersArtilleryHull => breakers::land::artillery_hull(mesh),
        Shape::BreakersArtillery => breakers::land::artillery(mesh),
        Shape::BreakersCasemateHull => breakers::land::casemate_hull(mesh),
        Shape::BreakersHeavyArtillery => breakers::land::heavy_artillery(mesh),
        Shape::BreakersWheeledHull => breakers::land::wheeled_hull(mesh),
        Shape::BreakersTruckAntiAir => breakers::land::truck_anti_air(mesh),
        Shape::BreakersFlakHull => breakers::land::flak_hull(mesh),
        Shape::BreakersFlakTurret => breakers::land::flak_turret(mesh),
        Shape::BreakersMissileTruck => breakers::land::missile_truck(mesh),
        Shape::BreakersMissileRack => breakers::land::missile_rack(mesh),
        Shape::BreakersShieldCarrier => breakers::land::shield_carrier(mesh),
        Shape::BreakersShieldEmitter => breakers::land::shield_emitter(mesh),
        Shape::BreakersEngineerHull => breakers::land::engineer_hull(mesh),
        Shape::BreakersCombatEngineerHull => breakers::land::combat_engineer_hull(mesh),
        Shape::BreakersEngineer => breakers::land::engineer(mesh),
        Shape::BreakersEngineerT2 => breakers::land::engineer_t2(mesh),
        Shape::BreakersEngineerT3 => breakers::land::engineer_t3(mesh),
        Shape::BreakersLandScout => breakers::land::land_scout(mesh),
        Shape::BreakersBotLegs => breakers::land::bot_legs(mesh),
        Shape::BreakersBot => breakers::land::bot(mesh),
        Shape::BreakersGrenadierWalker => breakers::land::grenadier_walker(mesh),
        Shape::BreakersSiegeWalker => breakers::land::siege_walker(mesh),
        Shape::BreakersHeavyWalkerLegs => breakers::land::heavy_walker_legs(mesh),
        Shape::BreakersHeavyWalker => breakers::land::heavy_walker(mesh),
        Shape::BreakersShearLegs => breakers::land::shear_legs(mesh),
        Shape::BreakersShear => breakers::land::shear(mesh),
        Shape::BreakersMaulHull => breakers::land::maul_hull(mesh),
        Shape::BreakersMaul => breakers::land::maul(mesh),
        Shape::BreakersCommander => breakers::land::commander(mesh),
        Shape::BreakersCommanderLegs => breakers::land::commander_legs(mesh),
        Shape::BreakersFieldRig => breakers::land::field_rig(mesh),
        Shape::BreakersFieldRigLegs => breakers::land::field_rig_legs(mesh),
        Shape::BreakersPintleGun => breakers::land::pintle_gun(mesh),
        Shape::BreakersFrigate => breakers::ships::frigate(mesh),
        Shape::BreakersDestroyer => breakers::ships::destroyer(mesh),
        Shape::BreakersCruiser => breakers::ships::cruiser(mesh),
        Shape::BreakersBattleship => breakers::ships::battleship(mesh),
        Shape::BreakersBattlecruiser => breakers::ships::battlecruiser(mesh),
        Shape::BreakersSubmarine => breakers::ships::submarine(mesh),
        Shape::BreakersMissileSubmarine => breakers::ships::missile_submarine(mesh),
        Shape::BreakersEscortCorvette => breakers::ships::escort_corvette(mesh),
        Shape::BreakersTorpedoBoat => breakers::ships::torpedo_boat(mesh),
        Shape::BreakersCutter => breakers::ships::cutter(mesh),
        Shape::BreakersCourser => breakers::land::courser(mesh),
        Shape::BreakersCourserGun => breakers::land::courser_gun(mesh),
        Shape::Drophammer => mesh.shrunk(GREAT_WALKER_SHARE, CLEAVER_FEET, garrison::land::drophammer),
        Shape::DrophammerGun => mesh.shrunk(GREAT_WALKER_GUN_SHARE, [0.0; 3], garrison::land::drophammer_gun),
        Shape::Gatehouse => mesh.shrunk(GREAT_WALKER_SHARE, CLEAVER_FEET, garrison::land::gatehouse),
        Shape::GatehouseGun => mesh.shrunk(GREAT_WALKER_GUN_SHARE, [0.0; 3], garrison::land::gatehouse_gun),
        Shape::GreatWalkerLegs => mesh.shrunk(GREAT_WALKER_SHARE, CLEAVER_FEET, garrison::land::great_walker_legs),
        Shape::BreakersCleaver => mesh.shrunk(CLEAVER_SHARE, CLEAVER_FEET, breakers::land::cleaver),
        Shape::BreakersCleaverLegs => mesh.shrunk(CLEAVER_SHARE, CLEAVER_FEET, breakers::land::cleaver_legs),
        Shape::BreakersCleaverGun => mesh.shrunk(CLEAVER_GUN_SHARE, [0.0; 3], breakers::land::cleaver_gun),
        Shape::BreakersNavalTurret => breakers::ships::naval_turret(mesh),
        Shape::BreakersDeckGun => breakers::ships::deck_gun(mesh),
        Shape::BreakersShipAntiAir => breakers::ships::ship_anti_air(mesh),
        Shape::BreakersShipSam => breakers::ships::ship_sam(mesh),
        Shape::BreakersLaserTurret => breakers::ships::laser_turret(mesh),
        Shape::BreakersAircraft => breakers::aircraft::aircraft(mesh),
        Shape::BreakersScout => breakers::aircraft::scout(mesh),
        Shape::BreakersBomber => breakers::aircraft::bomber(mesh),
        Shape::BreakersAirSuperiority => breakers::aircraft::air_superiority(mesh),
        Shape::BreakersFighterBomber => breakers::aircraft::fighter_bomber(mesh),
        Shape::BreakersAdze => breakers::aircraft::adze(mesh),
        Shape::BreakersTorpedoBomber => breakers::aircraft::torpedo_bomber(mesh),
        Shape::BreakersStrategicBomber => breakers::aircraft::strategic_bomber(mesh),
        Shape::BreakersSpyPlane => breakers::aircraft::spy_plane(mesh),
        Shape::BreakersGunship => breakers::aircraft::gunship(mesh),
        Shape::BreakersHeavyGunship => breakers::aircraft::heavy_gunship(mesh),
        Shape::BreakersTransport => breakers::aircraft::transport(mesh),
        Shape::BreakersTransportT2 => breakers::aircraft::transport_t2(mesh),
        Shape::BreakersTransportT3 => breakers::aircraft::transport_t3(mesh),
        Shape::BreakersChinTurret => breakers::aircraft::chin_turret(mesh),
        Shape::BreakersDorsalTurret => breakers::aircraft::dorsal_turret(mesh),
        Shape::BreakersFactory => breakers::structures::factory(mesh),
        Shape::BreakersFactoryT2 => breakers::structures::factory_t2(mesh),
        Shape::BreakersFactoryT3 => breakers::structures::factory_t3(mesh),
        Shape::BreakersFactoryT2Support => breakers::structures::factory_t2_support(mesh),
        Shape::BreakersFactoryT3Support => breakers::structures::factory_t3_support(mesh),
        Shape::BreakersAirFactory => breakers::structures::air_factory(mesh),
        Shape::BreakersAirFactoryT2 => breakers::structures::air_factory_t2(mesh),
        Shape::BreakersAirFactoryT3 => breakers::structures::air_factory_t3(mesh),
        Shape::BreakersAirFactoryT2Support => breakers::structures::air_factory_t2_support(mesh),
        Shape::BreakersAirFactoryT3Support => breakers::structures::air_factory_t3_support(mesh),
        Shape::BreakersNavalFactory => breakers::structures::naval_factory(mesh),
        Shape::BreakersNavalFactoryT2 => breakers::structures::naval_factory_t2(mesh),
        Shape::BreakersNavalFactoryT3 => breakers::structures::naval_factory_t3(mesh),
        Shape::BreakersNavalFactoryT2Support => breakers::structures::naval_factory_t2_support(mesh),
        Shape::BreakersNavalFactoryT3Support => breakers::structures::naval_factory_t3_support(mesh),
        Shape::BreakersRigYard => breakers::structures::rig_yard(mesh),
        Shape::BreakersExtractor => breakers::structures::extractor(mesh),
        Shape::BreakersExtractorT2 => breakers::structures::extractor_t2(mesh),
        Shape::BreakersExtractorT3 => breakers::structures::extractor_t3(mesh),
        Shape::BreakersGenerator => breakers::structures::generator(mesh),
        Shape::BreakersGeneratorT2 => breakers::structures::generator_t2(mesh),
        Shape::BreakersGeneratorT3 => breakers::structures::generator_t3(mesh),
        Shape::BreakersGeothermalPlant => breakers::structures::geothermal_plant(mesh),
        Shape::BreakersFabricator => breakers::structures::fabricator(mesh),
        Shape::BreakersFabricatorT3 => breakers::structures::fabricator_t3(mesh),
        Shape::BreakersStorage => breakers::structures::storage(mesh),
        Shape::BreakersEnergyStorage => breakers::structures::energy_storage(mesh),
        Shape::BreakersPointDefenseBase => breakers::structures::point_defense_base(mesh),
        Shape::BreakersPointDefenseBaseT2 => breakers::structures::point_defense_base_t2(mesh),
        Shape::BreakersHeavyDefenseBase => breakers::structures::heavy_defense_base(mesh),
        Shape::BreakersPointDefense => breakers::structures::point_defense(mesh),
        Shape::BreakersPointDefenseT2 => mesh.squeezed(T2_POINT_DEFENSE_SQUEEZE, [0.0, 0.0, -0.5], breakers::structures::point_defense_t2),
        Shape::BreakersHeavyPointDefense => mesh.squeezed(HEAVY_POINT_DEFENSE_SQUEEZE, [0.0, 0.0, -0.5], breakers::structures::heavy_point_defense),
        Shape::BreakersTorpedoLauncher => breakers::structures::torpedo_launcher(mesh),
        Shape::BreakersTorpedoLauncherT2 => breakers::structures::torpedo_launcher_t2(mesh),
        Shape::BreakersAntiAirMount => breakers::structures::anti_air_mount(mesh),
        Shape::BreakersAntiAirGun => breakers::structures::anti_air_gun(mesh),
        Shape::BreakersFlakPit => breakers::structures::flak_pit(mesh),
        Shape::BreakersFlakGun => breakers::structures::flak_gun(mesh),
        Shape::BreakersSamOutriggers => breakers::structures::sam_outriggers(mesh),
        Shape::BreakersSamLauncher => breakers::structures::sam_launcher(mesh),
        Shape::BreakersArtilleryPad => breakers::structures::artillery_pad(mesh),
        Shape::BreakersArtilleryGun => mesh.squeezed(T2_ARTILLERY_SQUEEZE, [0.0, 0.0, -0.5], breakers::structures::artillery_gun),
        Shape::BreakersArtilleryEmplacement => breakers::structures::artillery_emplacement(mesh),
        Shape::BreakersArtilleryGunT3 => breakers::structures::artillery_gun_t3(mesh),
        Shape::BreakersShieldGenerator => breakers::structures::shield_generator(mesh),
        Shape::BreakersShieldGeneratorT3 => breakers::structures::shield_generator_t3(mesh),
        Shape::BreakersMissileLauncher => breakers::structures::missile_launcher(mesh),
        Shape::BreakersMissileDefense => breakers::structures::missile_defense(mesh),
        Shape::BreakersNukeSilo => breakers::structures::nuke_silo(mesh),
        Shape::BreakersStrategicInterceptorSilo => breakers::structures::strategic_interceptor_silo(mesh),
        Shape::BreakersRadar => breakers::structures::radar(mesh),
        Shape::BreakersRadarT2 => breakers::structures::radar_t2(mesh),
        Shape::BreakersDeepScan => breakers::structures::deep_scan(mesh),
        Shape::BreakersSonar => breakers::structures::sonar(mesh),
        Shape::BreakersSonarT2 => breakers::structures::sonar_t2(mesh),
        Shape::BreakersSonarT3 => breakers::structures::sonar_t3(mesh),
        Shape::BreakersStealthGenerator => breakers::structures::stealth_generator(mesh),
        Shape::BreakersWall => breakers::structures::wall(mesh),
        Shape::BreakersAirfield => breakers::structures::airfield(mesh),
        Shape::Footing => scenery::footing(mesh),
        Shape::Apron => scenery::apron(mesh),
        Shape::Storage => garrison::structures::storage(mesh),
        Shape::PointDefenseBase => garrison::structures::point_defense_base(mesh),
        Shape::PointDefenseBaseT2 => garrison::structures::point_defense_base_t2(mesh),
        Shape::HeavyDefenseBase => garrison::structures::heavy_defense_base(mesh),
        Shape::AntiAirMount => garrison::structures::anti_air_mount(mesh),
        Shape::FlakPit => garrison::structures::flak_pit(mesh),
        Shape::SamOutriggers => garrison::structures::sam_outriggers(mesh),
        Shape::ArtilleryPad => garrison::structures::artillery_pad(mesh),
        Shape::LandScout => garrison::land::land_scout(mesh),
        Shape::GrenadierWalker => garrison::land::grenadier_walker(mesh),
        Shape::ShieldEmitter => garrison::land::shield_emitter(mesh),
        Shape::BulwarkEmitter => garrison::land::bulwark_emitter(mesh),
        Shape::HeavyWalker => garrison::land::heavy_walker(mesh),
        Shape::SiegeWalker => garrison::land::siege_walker(mesh),
        Shape::TorpedoBoat => garrison::ships::torpedo_boat(mesh),
        Shape::HeavyPointDefense => mesh.squeezed(HEAVY_POINT_DEFENSE_SQUEEZE, [0.0, 0.0, -0.5], garrison::structures::heavy_point_defense),
        Shape::Transport => garrison::aircraft::transport(mesh),
        Shape::Wall => garrison::structures::wall(mesh),
        Shape::PointDefense => garrison::structures::point_defense(mesh),
        Shape::Shell => scenery::shell(mesh),
        Shape::Round => scenery::round(mesh),
        Shape::Missile => scenery::missile(mesh),
        Shape::Wreck => scenery::wreck(mesh),
        Shape::Tree => scenery::tree(mesh),
        Shape::Broadleaf => scenery::broadleaf(mesh),
        Shape::Palm => scenery::palm(mesh),
        Shape::Shrub => scenery::shrub(mesh),
        Shape::Snag => scenery::snag(mesh),
        Shape::Boulder => scenery::boulder(mesh),
        Shape::GrassTuft => scenery::grass_tuft(mesh),
        Shape::Bush => scenery::bush(mesh),
        Shape::Flower => scenery::flower(mesh),
        Shape::Pebble => scenery::pebble(mesh),
        Shape::Reed => scenery::reed(mesh),
        Shape::PodPetal => scenery::pod_petal(mesh),
        Shape::PodCap => scenery::pod_cap(mesh),
        Shape::Gull => scenery::gull(mesh),
        Shape::Slab => scenery::slab(mesh),
        Shape::Rock => scenery::rock(mesh),
        Shape::ShieldGenerator => garrison::structures::shield_generator(mesh),
        Shape::MissileLauncher => garrison::structures::missile_launcher(mesh),
        Shape::MissileDefense => garrison::structures::missile_defense(mesh),
        Shape::NukeSilo => garrison::structures::nuke_silo(mesh),
        Shape::StrategicInterceptorSilo => garrison::structures::strategic_interceptor_silo(mesh),
        Shape::Radar => garrison::structures::radar(mesh),
        Shape::StealthGenerator => garrison::structures::stealth_generator(mesh),
        Shape::GeothermalPlant => garrison::structures::geothermal_plant(mesh),
        Shape::Fabricator => garrison::structures::fabricator(mesh),
        Shape::Aircraft => garrison::aircraft::aircraft(mesh),
        Shape::Scout => garrison::aircraft::scout(mesh),
        Shape::FighterBomber => garrison::aircraft::fighter_bomber(mesh),
        Shape::TorpedoBomber => garrison::aircraft::torpedo_bomber(mesh),
        Shape::Scaffold => scenery::scaffold(mesh),
        Shape::Fireball => scenery::fireball(mesh),
        Shape::Flare => scenery::flare(mesh),
        Shape::LightRing => scenery::light_ring(mesh),
        Shape::Streak => scenery::streak(mesh),
        Shape::SurveyMissile => scenery::survey_missile(mesh),
        Shape::BreakersMissile => scenery::breakers_missile(mesh),
        Shape::SurveyRound => scenery::survey_round(mesh),
        Shape::BreakersRound => scenery::breakers_round(mesh),
        Shape::Smoke => scenery::smoke(mesh),
        Shape::Wake => scenery::wake(mesh),
        Shape::Scar => scenery::scar(mesh),
        Shape::AirSuperiority => garrison::aircraft::air_superiority(mesh),
        Shape::Bomber => garrison::aircraft::bomber(mesh),
        Shape::Gunship => garrison::aircraft::gunship(mesh),
        Shape::HeavyGunship => garrison::aircraft::heavy_gunship(mesh),
        Shape::StrategicBomber => garrison::aircraft::strategic_bomber(mesh),
        Shape::FlakGun => garrison::structures::flak_gun(mesh),
        Shape::SamLauncher => garrison::structures::sam_launcher(mesh),
        Shape::ArtilleryGun => mesh.squeezed(T2_ARTILLERY_SQUEEZE, [0.0, 0.0, -0.5], garrison::structures::artillery_gun),
        Shape::NavalFactory => garrison::structures::naval_factory(mesh),
        Shape::Frigate => garrison::ships::frigate(mesh),
        Shape::Destroyer => garrison::ships::destroyer(mesh),
        Shape::Cruiser => garrison::ships::cruiser(mesh),
        Shape::Battleship => garrison::ships::battleship(mesh),
        Shape::Battlecruiser => garrison::ships::battlecruiser(mesh),
        Shape::Submarine => garrison::ships::submarine(mesh),
        Shape::MissileSubmarine => garrison::ships::missile_submarine(mesh),
        Shape::EscortCorvette => garrison::ships::escort_corvette(mesh),
        Shape::FactoryT2 => garrison::structures::factory_t2(mesh),
        Shape::FactoryT3 => garrison::structures::factory_t3(mesh),
        Shape::AirFactory => garrison::structures::air_factory(mesh),
        Shape::AirFactoryT2 => garrison::structures::air_factory_t2(mesh),
        Shape::AirFactoryT3 => garrison::structures::air_factory_t3(mesh),
        Shape::GeneratorT2 => garrison::structures::generator_t2(mesh),
        Shape::GeneratorT3 => garrison::structures::generator_t3(mesh),
        Shape::ExtractorT2 => garrison::structures::extractor_t2(mesh),
        Shape::ExtractorT3 => garrison::structures::extractor_t3(mesh),
        Shape::NavalFactoryT2 => garrison::structures::naval_factory_t2(mesh),
        Shape::NavalFactoryT3 => garrison::structures::naval_factory_t3(mesh),
        Shape::FactoryT2Support => garrison::structures::factory_t2_support(mesh),
        Shape::FactoryT3Support => garrison::structures::factory_t3_support(mesh),
        Shape::AirFactoryT2Support => garrison::structures::air_factory_t2_support(mesh),
        Shape::AirFactoryT3Support => garrison::structures::air_factory_t3_support(mesh),
        Shape::NavalFactoryT2Support => garrison::structures::naval_factory_t2_support(mesh),
        Shape::NavalFactoryT3Support => garrison::structures::naval_factory_t3_support(mesh),
        Shape::TorpedoLauncher => garrison::structures::torpedo_launcher(mesh),
        Shape::TorpedoLauncherT2 => garrison::structures::torpedo_launcher_t2(mesh),
        Shape::EngineerT2 => garrison::land::engineer_t2(mesh),
        Shape::EngineerT3 => garrison::land::engineer_t3(mesh),
        Shape::TransportT2 => garrison::aircraft::transport_t2(mesh),
        Shape::TransportT3 => garrison::aircraft::transport_t3(mesh),
        Shape::SpyPlane => garrison::aircraft::spy_plane(mesh),
        Shape::FieldRig => garrison::land::field_rig(mesh),
        Shape::FieldRigLegs => garrison::land::field_rig_legs(mesh),
        Shape::RadarT2 => garrison::structures::radar_t2(mesh),
        Shape::SonarT2 => garrison::structures::sonar_t2(mesh),
        Shape::SonarT3 => garrison::structures::sonar_t3(mesh),
        Shape::PointDefenseT2 => mesh.squeezed(T2_POINT_DEFENSE_SQUEEZE, [0.0, 0.0, -0.5], garrison::structures::point_defense_t2),
        Shape::ArtilleryGunT3 => garrison::structures::artillery_gun_t3(mesh),
        Shape::ArtilleryEmplacement => garrison::structures::artillery_emplacement(mesh),
        Shape::ShieldGeneratorT3 => garrison::structures::shield_generator_t3(mesh),
        Shape::FabricatorT3 => garrison::structures::fabricator_t3(mesh),
        Shape::FlakHull => garrison::land::flak_hull(mesh),
        Shape::Airfield => garrison::structures::airfield(mesh),
        Shape::AntiAirGun => garrison::structures::anti_air_gun(mesh),
        Shape::RigYard => garrison::structures::rig_yard(mesh),
        Shape::Dome => scenery::dome(mesh),
        Shape::MissileTruck => garrison::land::missile_truck(mesh),
        Shape::BulwarkHull => garrison::land::bulwark_hull(mesh),
        Shape::ShieldCarrier => garrison::land::shield_carrier(mesh),
        Shape::CasemateHull => garrison::land::casemate_hull(mesh),
        Shape::CombatEngineerHull => garrison::land::combat_engineer_hull(mesh),
        Shape::TruckAntiAir => garrison::land::truck_anti_air(mesh),
        Shape::FlakTurret => garrison::land::flak_turret(mesh),
        Shape::NavalTurret => garrison::ships::naval_turret(mesh),
        Shape::DeckGun => garrison::ships::deck_gun(mesh),
        Shape::ShipAntiAir => garrison::ships::ship_anti_air(mesh),
        Shape::ShipSam => garrison::ships::ship_sam(mesh),
        Shape::ChinTurret => garrison::aircraft::chin_turret(mesh),
        Shape::DorsalTurret => garrison::aircraft::dorsal_turret(mesh),
        Shape::PintleGun => garrison::land::pintle_gun(mesh),
        Shape::MuzzleFlash => scenery::muzzle_flash(mesh),
        Shape::LaserTurret => garrison::ships::laser_turret(mesh),
        Shape::Beam => scenery::beam(mesh),
        Shape::Cable => scenery::cable(mesh),
        Shape::JunctionBox => scenery::junction_box(mesh),
        Shape::SelectionRing => scenery::selection_ring(mesh),
        Shape::SurveyHeavyTankHull => directorate::land::heavy_tank_hull(mesh),
        Shape::SurveyTankHull => directorate::land::tank_hull(mesh),
        Shape::SurveyTank => directorate::land::tank(mesh),
        Shape::SurveyLaserTank => directorate::land::laser_tank(mesh),
        Shape::SurveyBotLegs => directorate::land::bot_legs(mesh),
        Shape::SurveyBot => directorate::land::bot(mesh),
        Shape::SurveyHeavyWalkerLegs => directorate::land::heavy_walker_legs(mesh),
        Shape::SurveyHeavyWalker => directorate::land::heavy_walker(mesh),
        Shape::SurveyArtilleryHull => directorate::land::artillery_hull(mesh),
        Shape::SurveyArtillery => directorate::land::artillery(mesh),
        Shape::SurveyWheeledHull => directorate::land::wheeled_hull(mesh),
        Shape::SurveyTruckAntiAir => directorate::land::truck_anti_air(mesh),
        Shape::SurveyFlakHull => directorate::land::flak_hull(mesh),
        Shape::SurveyFlakTurret => directorate::land::flak_turret(mesh),
        Shape::SurveyMissileTruck => directorate::land::missile_truck(mesh),
        Shape::SurveyMissileRack => directorate::land::missile_rack(mesh),
        Shape::SurveyShieldCarrier => directorate::land::shield_carrier(mesh),
        Shape::SurveyShieldEmitter => directorate::land::shield_emitter(mesh),
        Shape::SurveyCasemateHull => directorate::land::casemate_hull(mesh),
        Shape::SurveyHeavyArtillery => directorate::land::heavy_artillery(mesh),
        Shape::SurveyGrenadierWalker => directorate::land::grenadier_walker(mesh),
        Shape::SurveySiegeWalker => directorate::land::siege_walker(mesh),
        Shape::SurveyEngineerHull => directorate::land::engineer_hull(mesh),
        Shape::SurveyCombatEngineerHull => directorate::land::combat_engineer_hull(mesh),
        Shape::SurveyLandScout => directorate::land::land_scout(mesh),
        Shape::SurveyHoverHull => directorate::land::hover_hull(mesh),
        Shape::SurveyFrigate => directorate::ships::frigate(mesh),
        Shape::SurveyDestroyer => directorate::ships::destroyer(mesh),
        Shape::SurveyCruiser => directorate::ships::cruiser(mesh),
        Shape::SurveyBattleship => directorate::ships::battleship(mesh),
        Shape::SurveyBattlecruiser => directorate::ships::battlecruiser(mesh),
        Shape::SurveySubmarine => directorate::ships::submarine(mesh),
        Shape::SurveyFathom => directorate::ships::fathom(mesh),
        Shape::SurveyAzimuthHull => directorate::land::azimuth_hull(mesh),
        Shape::SurveyAzimuthRack => directorate::land::azimuth_rack(mesh),
        Shape::SurveyZenith => directorate::ships::zenith(mesh),
        Shape::SurveySextantHull => directorate::land::sextant_hull(mesh),
        Shape::SurveySextant => directorate::land::sextant(mesh),
        Shape::SurveyPlumb => directorate::aircraft::plumb(mesh),
        Shape::MalletHull => garrison::land::mallet_hull(mesh),
        Shape::Mallet => garrison::land::mallet(mesh),
        Shape::SurveyMissileSubmarine => directorate::ships::missile_submarine(mesh),
        Shape::SurveyEscortCorvette => directorate::ships::escort_corvette(mesh),
        Shape::SurveyCommander => directorate::land::commander(mesh),
        Shape::SurveyCommanderLegs => directorate::land::commander_legs(mesh),
        Shape::SurveyFieldRig => directorate::land::field_rig(mesh),
        Shape::SurveyFieldRigLegs => directorate::land::field_rig_legs(mesh),
        Shape::SurveyTorpedoBoat => directorate::ships::torpedo_boat(mesh),
        Shape::SurveyNavalTurret => directorate::ships::naval_turret(mesh),
        Shape::SurveyDeckGun => directorate::ships::deck_gun(mesh),
        Shape::SurveyShipAntiAir => directorate::ships::ship_anti_air(mesh),
        Shape::SurveyShipSam => directorate::ships::ship_sam(mesh),
        Shape::SurveyLaserTurret => directorate::ships::laser_turret(mesh),
        Shape::SurveyAircraft => directorate::aircraft::aircraft(mesh),
        Shape::SurveyScout => directorate::aircraft::scout(mesh),
        Shape::SurveyBomber => directorate::aircraft::bomber(mesh),
        Shape::SurveyAirSuperiority => directorate::aircraft::air_superiority(mesh),
        Shape::SurveyFighterBomber => directorate::aircraft::fighter_bomber(mesh),
        Shape::SurveyTorpedoBomber => directorate::aircraft::torpedo_bomber(mesh),
        Shape::SurveyEcliptic => directorate::aircraft::ecliptic(mesh),
        Shape::SurveyStrategicBomber => directorate::aircraft::strategic_bomber(mesh),
        Shape::SurveySpyPlane => directorate::aircraft::spy_plane(mesh),
        Shape::SurveyGunship => directorate::aircraft::gunship(mesh),
        Shape::SurveyHeavyGunship => directorate::aircraft::heavy_gunship(mesh),
        Shape::SurveyTransport => directorate::aircraft::transport(mesh),
        Shape::SurveyTransportT2 => directorate::aircraft::transport_t2(mesh),
        Shape::SurveyTransportT3 => directorate::aircraft::transport_t3(mesh),
        Shape::SurveyChinTurret => directorate::aircraft::chin_turret(mesh),
        Shape::SurveyDorsalTurret => directorate::aircraft::dorsal_turret(mesh),
        Shape::SurveyFactory => directorate::structures::factory(mesh),
        Shape::SurveyFactoryT2 => directorate::structures::factory_t2(mesh),
        Shape::SurveyFactoryT3 => directorate::structures::factory_t3(mesh),
        Shape::SurveyFactoryT2Support => directorate::structures::factory_t2_support(mesh),
        Shape::SurveyFactoryT3Support => directorate::structures::factory_t3_support(mesh),
        Shape::SurveyAirFactory => directorate::structures::air_factory(mesh),
        Shape::SurveyAirFactoryT2 => directorate::structures::air_factory_t2(mesh),
        Shape::SurveyAirFactoryT3 => directorate::structures::air_factory_t3(mesh),
        Shape::SurveyAirFactoryT2Support => directorate::structures::air_factory_t2_support(mesh),
        Shape::SurveyAirFactoryT3Support => directorate::structures::air_factory_t3_support(mesh),
        Shape::SurveyNavalFactory => directorate::structures::naval_factory(mesh),
        Shape::SurveyNavalFactoryT2 => directorate::structures::naval_factory_t2(mesh),
        Shape::SurveyNavalFactoryT3 => directorate::structures::naval_factory_t3(mesh),
        Shape::SurveyNavalFactoryT2Support => directorate::structures::naval_factory_t2_support(mesh),
        Shape::SurveyNavalFactoryT3Support => directorate::structures::naval_factory_t3_support(mesh),
        Shape::SurveyRaiseRing => directorate::structures::raise_ring(mesh),
        Shape::SurveyExtractor => directorate::structures::extractor(mesh),
        Shape::SurveyExtractorT2 => directorate::structures::extractor_t2(mesh),
        Shape::SurveyExtractorT3 => directorate::structures::extractor_t3(mesh),
        Shape::SurveyGenerator => directorate::structures::generator(mesh),
        Shape::SurveyGeneratorT2 => directorate::structures::generator_t2(mesh),
        Shape::SurveyGeneratorT3 => directorate::structures::generator_t3(mesh),
        Shape::SurveyEngineer => directorate::land::engineer(mesh),
        Shape::SurveyEngineerT2 => directorate::land::engineer_t2(mesh),
        Shape::SurveyEngineerT3 => directorate::land::engineer_t3(mesh),
        Shape::SurveyPintleGun => directorate::land::pintle_gun(mesh),
        Shape::SurveyRigYard => directorate::structures::rig_yard(mesh),
        Shape::SurveyGeothermalPlant => directorate::structures::geothermal_plant(mesh),
        Shape::SurveyFabricator => directorate::structures::fabricator(mesh),
        Shape::SurveyFabricatorT3 => directorate::structures::fabricator_t3(mesh),
        Shape::SurveyStorage => directorate::structures::storage(mesh),
        Shape::SurveyEnergyStorage => directorate::structures::energy_storage(mesh),
        Shape::SurveyPointDefenseBase => directorate::structures::point_defense_base(mesh),
        Shape::SurveyPointDefense => directorate::structures::point_defense(mesh),
        Shape::SurveyPointDefenseBaseT2 => directorate::structures::point_defense_base_t2(mesh),
        Shape::SurveyPointDefenseT2 => mesh.squeezed(T2_POINT_DEFENSE_SQUEEZE, [0.0, 0.0, -0.5], directorate::structures::point_defense_t2),
        Shape::SurveyHeavyDefenseBase => directorate::structures::heavy_defense_base(mesh),
        Shape::SurveyHeavyPointDefense => mesh.squeezed(HEAVY_POINT_DEFENSE_SQUEEZE, [0.0, 0.0, -0.5], directorate::structures::heavy_point_defense),
        Shape::SurveyTorpedoLauncher => directorate::structures::torpedo_launcher(mesh),
        Shape::SurveyTorpedoLauncherT2 => directorate::structures::torpedo_launcher_t2(mesh),
        Shape::SurveyAntiAirMount => directorate::structures::anti_air_mount(mesh),
        Shape::SurveyAntiAirGun => directorate::structures::anti_air_gun(mesh),
        Shape::SurveyFlakPit => directorate::structures::flak_pit(mesh),
        Shape::SurveyFlakGun => directorate::structures::flak_gun(mesh),
        Shape::SurveySamOutriggers => directorate::structures::sam_outriggers(mesh),
        Shape::SurveySamLauncher => directorate::structures::sam_launcher(mesh),
        Shape::SurveyArtilleryPad => directorate::structures::artillery_pad(mesh),
        Shape::SurveyArtilleryGun => mesh.squeezed(T2_ARTILLERY_SQUEEZE, [0.0, 0.0, -0.5], directorate::structures::artillery_gun),
        Shape::SurveyArtilleryEmplacement => directorate::structures::artillery_emplacement(mesh),
        Shape::SurveyArtilleryGunT3 => directorate::structures::artillery_gun_t3(mesh),
        Shape::SurveyShieldGenerator => directorate::structures::shield_generator(mesh),
        Shape::SurveyShieldGeneratorT3 => directorate::structures::shield_generator_t3(mesh),
        Shape::SurveyMissileLauncher => directorate::structures::missile_launcher(mesh),
        Shape::SurveyMissileDefense => directorate::structures::missile_defense(mesh),
        Shape::SurveyNukeSilo => directorate::structures::nuke_silo(mesh),
        Shape::SurveyStrategicInterceptorSilo => directorate::structures::strategic_interceptor_silo(mesh),
        Shape::SurveyRadar => directorate::structures::radar(mesh),
        Shape::SurveyRadarT2 => directorate::structures::radar_t2(mesh),
        Shape::SurveyDeepScan => directorate::structures::deep_scan(mesh),
        Shape::SurveySonar => directorate::structures::sonar(mesh),
        Shape::SurveySonarT2 => directorate::structures::sonar_t2(mesh),
        Shape::SurveySonarT3 => directorate::structures::sonar_t3(mesh),
        Shape::SurveyStealthGenerator => directorate::structures::stealth_generator(mesh),
        Shape::SurveyWall => directorate::structures::wall(mesh),
        Shape::SurveyAirfield => directorate::structures::airfield(mesh),
        Shape::SurveyHeavyTank => directorate::land::heavy_tank(mesh),
        Shape::Halo => scenery::halo(mesh),
        Shape::SelectionBox => scenery::selection_box(mesh),
    }
}

/// Whether a shape is shaded darker where its parts crowd one another (`Some`), and if so
/// whether it stands on the ground, which crowds its lowest parts too. Markers and effects are
/// not shaded so; aircraft fly and ships float, clear of the ground at the bottom of their box.
const fn occlusion_ground(shape: Shape) -> Option<bool> {
    match shape {
        Shape::Cube
        | Shape::Shell
        | Shape::Round
        | Shape::Missile
        | Shape::Fireball
        | Shape::MuzzleFlash
        | Shape::Smoke
        | Shape::Flare
        | Shape::LightRing
        | Shape::Streak
        | Shape::SurveyMissile
        | Shape::BreakersMissile
        | Shape::SurveyRound
        | Shape::BreakersRound
        | Shape::Wake
        | Shape::Scar
        | Shape::Dome
        | Shape::SelectionRing
        | Shape::SelectionBox
        | Shape::Halo
        | Shape::Beam
        | Shape::Cable => None,
        Shape::Aircraft
        | Shape::Bomber
        | Shape::Gunship
        | Shape::StrategicBomber
        | Shape::AirSuperiority
        | Shape::HeavyGunship
        | Shape::Transport
        | Shape::TransportT2
        | Shape::TransportT3
        | Shape::Scout
        | Shape::SpyPlane
        | Shape::FighterBomber
        | Shape::TorpedoBomber
        | Shape::Frigate
        | Shape::Destroyer
        | Shape::Cruiser
        | Shape::Battleship
        | Shape::Battlecruiser
        | Shape::Submarine
        | Shape::MissileSubmarine
        | Shape::EscortCorvette
        | Shape::TorpedoBoat
        | Shape::NavalTurret
        | Shape::LaserTurret
        | Shape::DeckGun
        | Shape::ShipAntiAir
        | Shape::ShipSam
        | Shape::ChinTurret
        | Shape::DorsalTurret
        | Shape::RampartGun
        | Shape::Dreadnought
        | Shape::DreadnoughtTurret
        | Shape::SurveyMeridian
        | Shape::SurveyMeridianLaser
        | Shape::SurveyIsobathLaser
        | Shape::BreakersFrigate
        | Shape::BreakersDestroyer
        | Shape::BreakersCruiser
        | Shape::BreakersBattleship
        | Shape::BreakersBattlecruiser
        | Shape::BreakersSubmarine
        | Shape::BreakersMissileSubmarine
        | Shape::BreakersEscortCorvette
        | Shape::BreakersTorpedoBoat
        | Shape::BreakersCutter
        | Shape::BreakersCourserGun
        | Shape::BreakersCleaverGun
        | Shape::BreakersNavalTurret
        | Shape::BreakersDeckGun
        | Shape::BreakersShipAntiAir
        | Shape::BreakersShipSam
        | Shape::BreakersLaserTurret
        | Shape::BreakersAircraft
        | Shape::BreakersScout
        | Shape::BreakersBomber
        | Shape::BreakersAirSuperiority
        | Shape::BreakersFighterBomber
        | Shape::BreakersAdze
        | Shape::BreakersTorpedoBomber
        | Shape::BreakersStrategicBomber
        | Shape::BreakersSpyPlane
        | Shape::BreakersGunship
        | Shape::BreakersHeavyGunship
        | Shape::BreakersTransport
        | Shape::BreakersTransportT2
        | Shape::BreakersTransportT3
        | Shape::BreakersChinTurret
        | Shape::BreakersDorsalTurret
        | Shape::Gull => Some(false),
        _ => Some(true),
    }
}

/// How far the sides of a box-built land unit's boxes lean in, as a share of their height, so
/// that its hulls, turrets, and housings read as sloped armor rather than as blocks: about 17
/// degrees, well inside `SMOOTH_CREASE_DEGREES`' crisp edges. It costs no triangles.
const ARMOR_SLOPE: f32 = 0.3;
/// The most a leaning box's top is drawn in on each side, as a share of the box, so that thin
/// parts keep a top at least two fifths as wide as their foot.
const SLOPE_INSET_MOST: f32 = 0.3;

/// Whether a shape is drawn in sloped armor (`ARMOR_SLOPE`): the land units built from boxes,
/// their hulls, turrets, and legs. The command rig and field rig keep their own lines.
const fn sloped_armor(shape: Shape) -> bool {
    matches!(
        shape,
        Shape::Bot
            | Shape::BotLegs
            | Shape::HeavyWalkerLegs
            | Shape::GrenadierWalker
            | Shape::HeavyWalker
            | Shape::SiegeWalker
            | Shape::Tank
            | Shape::TankHull
            | Shape::HeavyTank
            | Shape::HeavyTankHull
            | Shape::Artillery
            | Shape::ArtilleryHull
            | Shape::HeavyArtillery
            | Shape::CasemateHull
            | Shape::TruckAntiAir
            | Shape::WheeledHull
            | Shape::FlakTurret
            | Shape::FlakHull
            | Shape::HoverHull
            | Shape::MissileRack
            | Shape::MissileTruck
            | Shape::LandScout
            | Shape::ShieldEmitter
            | Shape::ShieldCarrier
            | Shape::Mallet
            | Shape::MalletHull
            | Shape::BulwarkHull
            | Shape::BulwarkEmitter
            | Shape::CombatEngineerHull
            | Shape::EngineerHull
            | Shape::RampartHull
            | Shape::RampartCitadel
            | Shape::RampartGun
    )
}

/// Faces meeting at less than this angle, in degrees, are shaded as one smooth surface, so that
/// round parts look round; sharper edges stay crisp: a box's corners, a bevel's 45 degrees, and
/// the rim of a cylinder's cap. Until 2026-11-23 every face was shaded flat, which made every
/// unit look cut from facets.
const SMOOTH_CREASE_DEGREES: f32 = 40.0;
/// Round parts asked for at least `ROUND_SIDES_LEAST` sides, and as wide as `ROUND_SIDES_RADIUS`
/// or wider, in shares of the shape's box, are drawn with twice as many, up to
/// `ROUND_SIDES_MOST`, so that their outlines look round too. Narrower parts, such as barrels and
/// bollards, are too small for their outline to show, and smooth shading is enough. Parts of
/// fewer sides, such as boulders, are faceted on purpose and keep theirs.
const ROUND_SIDES_LEAST: usize = 6;
const ROUND_SIDES_RADIUS: f32 = 0.06;
const ROUND_SIDES_MOST: usize = 24;

/// How many sides a round part of `radius` asked for with `sides` is drawn with
/// (`ROUND_SIDES_LEAST`).
fn round_sides(sides: usize, radius: f32) -> usize {
    if sides < ROUND_SIDES_LEAST || radius < ROUND_SIDES_RADIUS {
        return sides;
    }
    let doubled = if sides * 2 < ROUND_SIDES_MOST { sides * 2 } else { ROUND_SIDES_MOST };
    if doubled > sides { doubled } else { sides }
}

/// Shades faces that meet at a shallow angle as one smooth surface (`SMOOTH_CREASE_DEGREES`):
/// each vertex from `first` on takes the mean of the normals of the faces at its point that lie
/// within the crease of its own face, among parts that move alike.
fn smooth_normals(vertices: &mut [MeshVertex], first: usize) {
    let crease = SMOOTH_CREASE_DEGREES.to_radians().cos();
    let quantize = |value: f32| (value * 8192.0).round() as i32;
    let motion_bits = |material: u32| material & !(motion::MATERIAL_MASK | (0xff << motion::OPENNESS_SHIFT));
    let key = |vertex: &MeshVertex| (vertex.position.map(quantize), vertex.pivot.map(quantize), motion_bits(vertex.material));
    let mut groups: std::collections::BTreeMap<_, Vec<usize>> = std::collections::BTreeMap::new();
    for (index, vertex) in vertices.iter().enumerate().skip(first) {
        groups.entry(key(vertex)).or_default().push(index);
    }
    let faces: Vec<Vec3> = vertices.iter().map(|vertex| Vec3::from(vertex.normal)).collect();
    for members in groups.values().filter(|members| members.len() > 1) {
        for &index in members {
            let own = faces[index];
            let sum: Vec3 = members.iter().map(|&other| faces[other]).filter(|normal| normal.dot(own) >= crease).sum();
            vertices[index].normal = sum.try_normalize().unwrap_or(own).to_array();
        }
    }
}

/// The longest a side of a four-sided face may be, in shares of the shape's box, before the
/// face is cut into a grid for its shading.
const SUBDIVIDE_EDGE: f32 = 0.25;

/// Cells along each side of the grid a shape is sampled into for shading where parts meet.
const OPENNESS_CELLS: usize = 40;
/// How far, in shares of the shape's box, a vertex looks for parts crowding it.
const OPENNESS_REACH: f32 = 0.3;
/// How dark the most crowded vertex gets, as a share of its light.
const OPENNESS_FLOOR: f32 = 0.2;
/// How much darker the foot of a grounded shape is than its top.
const OPENNESS_FOOT: f32 = 0.22;

/// Works out how open each vertex of one shape is to the sky, from `first_vertex` on, and
/// keeps it in the top byte of its material: the shape's surfaces are marked in a grid, and
/// from each vertex a fan of rays over its side of the surface looks for them nearby. A
/// vertex in a corner, under an overhang, or by the ground sees less sky, and is shaded darker.
fn bake_openness(vertices: &mut [MeshVertex], first_vertex: usize, indices: &[u32], grounded: bool) {
    let cells = OPENNESS_CELLS;
    let cell = 1.0 / cells as f32;
    let index_of = |point: Vec3| -> Option<usize> {
        let at = ((point + Vec3::splat(0.5)) / cell).floor();
        if at.min_element() < 0.0 || at.max_element() >= cells as f32 {
            return None;
        }
        Some((at.z as usize * cells + at.y as usize) * cells + at.x as usize)
    };
    let mut solid = vec![false; cells * cells * cells];
    for triangle in indices.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|corner| Vec3::from(vertices[triangle[corner] as usize].position));
        let longest = (b - a).length().max((c - a).length()).max((c - b).length());
        let steps = ((longest / (cell * 0.5)).ceil() as usize).max(1);
        for i in 0..=steps {
            for j in 0..=steps - i {
                let (u, v) = (i as f32 / steps as f32, j as f32 / steps as f32);
                if let Some(at) = index_of(a + (b - a) * u + (c - a) * v) {
                    solid[at] = true;
                }
            }
        }
    }
    // A fixed fan of directions spread evenly over the hemisphere about +Z, low ones as many
    // as high, so that walls close by count: exaggerated, for a stylized look, beside light
    // from the sky, which falls mostly from overhead.
    const RAYS: usize = 32;
    let fan: Vec<Vec3> = (0..RAYS)
        .map(|index| {
            let height = (index as f32 + 0.5) / RAYS as f32;
            let around = index as f32 * 2.399_963;
            let spread = (1.0 - height * height).sqrt();
            Vec3::new(around.cos() * spread, around.sin() * spread, height)
        })
        .collect();
    let steps = (OPENNESS_REACH / cell).ceil() as usize;
    let mut done = std::collections::HashSet::new();
    for &index in indices {
        let index = index as usize;
        if index < first_vertex || !done.insert(index) {
            continue;
        }
        let vertex = vertices[index];
        let (normal, position) = (Vec3::from(vertex.normal), Vec3::from(vertex.position));
        if normal.length_squared() < 0.5 {
            continue;
        }
        // Turn the fan from +Z to the normal.
        let helper = if normal.z.abs() < 0.9 { Vec3::Z } else { Vec3::X };
        let side = helper.cross(normal).normalize();
        let other = normal.cross(side);
        let start = position + normal * cell * 1.5;
        let mut blocked = 0.0;
        for direction in &fan {
            let ray = side * direction.x + other * direction.y + normal * direction.z;
            for step in 0..steps {
                let point = start + ray * (step as f32 * cell);
                let hit = if grounded && point.z < -0.5 { true } else { index_of(point).is_some_and(|at| solid[at]) };
                if hit {
                    // Nearer parts crowd it more.
                    blocked += 1.0 - step as f32 / steps as f32 * 0.5;
                    break;
                }
            }
        }
        let mut openness = 1.0 - (blocked / RAYS as f32) * (1.0 - OPENNESS_FLOOR);
        // What stands on the ground darkens a little towards its foot, which grounds it.
        if grounded {
            openness *= 1.0 - OPENNESS_FOOT * (0.5 - position.z).clamp(0.0, 1.0);
        }
        let byte = (openness.clamp(0.0, 1.0) * 255.0).round() as u32;
        vertices[index].material = (vertex.material & !(0xff << motion::OPENNESS_SHIFT)) | (byte << motion::OPENNESS_SHIFT);
    }
}

/// Every shape, in one vertex and index buffer.
pub struct MeshSet {
    pub vertices: Vec<MeshVertex>,
    pub indices: Vec<u32>,
    /// The indices belonging to each shape, in the order of `Shape::ALL`.
    pub ranges: Vec<std::ops::Range<u32>>,
    /// The indices of each shape's far model, in the same order: a few boxes of its bulk and
    /// colors, drawn in its place once it is small on screen (`far_model`). A shape too simple to
    /// gain from one has its own indices here.
    pub far_ranges: Vec<std::ops::Range<u32>>,
    /// The indices of each shape's middle-distance model, in the same order: the whole shape
    /// but for its fine parts (`mid_model`), drawn once those would be a pixel or two across. A
    /// shape with no fine parts has its own indices here.
    pub mid_ranges: Vec<std::ops::Range<u32>>,
}

impl MeshSet {
    pub fn build() -> Self {
        let mut mesh = MeshBuilder::default();
        let mut ranges = Vec::with_capacity(Shape::COUNT);
        for shape in Shape::ALL {
            let start = mesh.indices.len() as u32;
            mesh.paint(Material::Trim);
            mesh.motion = 0;
            mesh.pivot = Vec3::ZERO;
            let first_vertex = mesh.vertices.len();
            mesh.subdivide = occlusion_ground(shape).is_some();
            mesh.slope = if sloped_armor(shape) {
                ARMOR_SLOPE
            } else {
                0.0
            };
            mesh.barrel_pivot = None;
            mesh.weapon = 0;
            build_shape(shape, &mut mesh);
            mesh.mark_edges(!shape.is_nature());
            smooth_normals(&mut mesh.vertices, first_vertex);
            for vertex in &mut mesh.vertices[first_vertex..] {
                vertex.material |= shape.wear() << motion::WEAR_SHIFT;
                if shape.is_stone() {
                    vertex.material |= motion::STONE;
                }
            }
            let end = mesh.indices.len() as u32;
            if let Some(grounded) = occlusion_ground(shape) {
                bake_openness(&mut mesh.vertices, first_vertex, &mesh.indices[start as usize..end as usize], grounded);
            }
            ranges.push(start..end);
        }
        // Far models are plain: upright boxes, lit as open to the sky, with nothing moving.
        mesh.motion = 0;
        mesh.pivot = Vec3::ZERO;
        mesh.subdivide = false;
        mesh.slope = 0.0;
        let far_ranges = ranges
            .iter()
            .map(|range| {
                let model = far_model(&mesh.vertices, &mesh.indices[range.start as usize..range.end as usize], FAR_CELLS);
                let start = mesh.indices.len() as u32;
                // Only where it saves most of the work.
                if model.triangles() * FAR_SAVING > (range.end - range.start) / 3 {
                    return range.clone();
                }
                model.add_to(&mut mesh);
                start..mesh.indices.len() as u32
            })
            .collect();
        let mid_ranges = ranges
            .iter()
            .map(|range| {
                let kept = mid_model(&mesh.vertices, &mesh.indices[range.start as usize..range.end as usize]);
                if kept.len() == (range.end - range.start) as usize {
                    return range.clone();
                }
                let start = mesh.indices.len() as u32;
                mesh.indices.extend(kept);
                start..mesh.indices.len() as u32
            })
            .collect();
        Self { vertices: mesh.vertices, indices: mesh.indices, ranges, far_ranges, mid_ranges }
    }

    /// Which shapes have fine detail (`motion::DETAIL`), in the order of `Shape::ALL`.
    pub fn detailed(&self) -> Vec<bool> {
        let fine = |index: &u32| self.vertices[*index as usize].material & motion::DETAIL != 0;
        self.ranges.iter().map(|range| self.indices[range.start as usize..range.end as usize].iter().any(fine)).collect()
    }
}

/// The longest side, as a share of the shape's box, of a part counted as fine detail: an
/// aerial, a bolt head, a hatch handle, a lamp. At the middle distance (`LOD_MID_RATIO` in
/// the pipeline) a shape is a few dozen pixels across, so such a part is a pixel or two.
pub const FINE_PART: f32 = 0.07;

/// A shape's indices without its fine parts (`FINE_PART`): each part is a run of triangles
/// sharing vertices, as every builder call makes one, and those whose whole extent is small
/// are left out. Team colors, glowing parts, and muzzle flashes always stay, as they carry
/// who owns a unit and what it is doing even when small.
fn mid_model(vertices: &[MeshVertex], indices: &[u32]) -> Vec<u32> {
    let Some(&lowest) = indices.iter().min() else {
        return Vec::new();
    };
    let highest = *indices.iter().max().expect("not empty") as usize;
    let base = lowest as usize;
    // Parts as sets of joined vertices.
    let mut parent: Vec<usize> = (0..=highest - base).collect();
    fn root(parent: &mut [usize], mut at: usize) -> usize {
        while parent[at] != at {
            parent[at] = parent[parent[at]];
            at = parent[at];
        }
        at
    }
    for triangle in indices.as_chunks::<3>().0 {
        let a = root(&mut parent, triangle[0] as usize - base);
        for &other in &triangle[1..] {
            let b = root(&mut parent, other as usize - base);
            parent[b] = a;
        }
    }
    let mut bounds: std::collections::BTreeMap<usize, (Vec3, Vec3, bool)> = std::collections::BTreeMap::new();
    for &index in indices {
        let part = root(&mut parent, index as usize - base);
        let vertex = &vertices[index as usize];
        let at = Vec3::from(vertex.position);
        let kind = vertex.material & motion::MATERIAL_MASK;
        let always = kind == Material::Trim as u32 || kind == Material::Glow as u32 || kind == Material::Fire as u32 || vertex.material & motion::FLASH != 0;
        let entry = bounds.entry(part).or_insert((at, at, false));
        entry.0 = entry.0.min(at);
        entry.1 = entry.1.max(at);
        entry.2 |= always;
    }
    let (low, high) = bounds.values().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(low, high), (min, max, _)| (low.min(*min), high.max(*max)));
    let fine = (high - low).max_element() * FINE_PART;
    indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|triangle| {
            if vertices[triangle[0] as usize].material & motion::DETAIL != 0 {
                return false;
            }
            let (min, max, always) = bounds[&root(&mut parent, triangle[0] as usize - base)];
            always || (max - min).max_element() >= fine
        })
        .flatten()
        .copied()
        .collect()
}

/// Every shape's muzzles, in the order of `Shape::ALL`, worked out once from the models.
static MUZZLES: std::sync::OnceLock<Vec<Vec<Muzzle>>> = std::sync::OnceLock::new();

/// Where shots leave a shape: its guns' muzzles and its launchers' mouths, in its own box, in
/// the order they are modeled. Empty for a shape that fires nothing.
pub fn muzzles(shape: Shape) -> &'static [Muzzle] {
    let all = MUZZLES.get_or_init(|| {
        Shape::ALL
            .into_iter()
            .map(|shape| {
                let mut mesh = MeshBuilder::default();
                build_shape(shape, &mut mesh);
                mesh.muzzles
            })
            .collect()
    });
    &all[shape as usize]
}

/// How many cells a side a shape is cut into, seen from above, for its far model: each cell
/// that the shape covers becomes one box.
const FAR_CELLS: usize = 3;
/// Where a laser turret's lens is, forward of its middle and above its foot, in its box: the
/// beam is drawn leaving it from here.
pub(super) const LASER_LENS: [f32; 2] = [0.2125, 0.09];

/// Where each of a ship's tactical missile defense mounts stands in its shape's box: one for
/// each mount the ship's blueprint gives it, since every mount is the same and a ship with two
/// stops missiles twice as often as a ship with one.
pub(super) const fn missile_defense_mounts(shape: Shape) -> &'static [[f32; 3]] {
    match shape {
        Shape::Cruiser | Shape::SurveyCruiser | Shape::BreakersCruiser => &[[-0.05, -0.165, 0.0], [0.05, -0.165, 0.0]],
        Shape::Battleship | Shape::SurveyBattleship | Shape::BreakersBattleship => &[[-0.05, -0.135, 0.08], [0.05, -0.135, 0.08]],
        Shape::Battlecruiser | Shape::SurveyBattlecruiser | Shape::BreakersBattlecruiser => &[[0.0, -0.11, 0.03]],
        Shape::SurveyZenith => &[[0.0, -0.36, -0.2]],
        _ => &[],
    }
}

/// How wide the tactical missile defense's dome is, in world units, on every ship that carries
/// one: each ship's shape divides it by the length it is drawn at.
const MISSILE_DEFENSE_WIDTH: f32 = 4.6;
/// How large the anti-air gun is drawn on a ship, as the side of its box in world units: about
/// half the turret's own size on land, and the same on every ship that carries one.
pub(super) const SHIP_ANTI_AIR_SIZE: f32 = 10.0;
/// And the SAM rack a ship carries, the same way.
pub(super) const SHIP_SAM_SIZE: f32 = 10.0;
/// How large a ship's anti-air gun or SAM rack is drawn in its own box, `Shape::ShipAntiAir`
/// or `Shape::ShipSam`: a little under the land structure's, to keep inside the box.
pub(super) const SHIP_MOUNT_SHARE: f32 = 0.85;

/// A far model is only made for a shape with at least this many times its triangles.
const FAR_SAVING: u32 = 3;
/// A cell is part of the far model if the shape covers this share of it, seen from above.
const FAR_COVER: f32 = 0.25;
/// Half the width of the speck at a far model's middle that grows into its dot.
const FAR_DOT_SPECK: f32 = 1.0e-4;

/// One box of a far model: its corners, and what its top is painted with (a material, with
/// `motion::PULSE` if it glows only at work).
struct FarBox {
    min: [f32; 3],
    max: [f32; 3],
    top: u32,
}

/// A shape's far model: its boxes, and how high the shape's top is.
struct FarModel {
    boxes: Vec<FarBox>,
    top: f32,
}

impl FarModel {
    fn triangles(&self) -> u32 {
        self.boxes.len() as u32 * 10 + 2
    }

    fn add_to(&self, mesh: &mut MeshBuilder) {
        for part in &self.boxes {
            let corners = |z: f32| [Vec3::new(part.min[0], part.min[1], z), Vec3::new(part.max[0], part.min[1], z), Vec3::new(part.max[0], part.max[1], z), Vec3::new(part.min[0], part.max[1], z)];
            let (bottom, top) = (corners(part.min[2]), corners(part.max[2]));
            let center = (Vec3::from(part.min) + Vec3::from(part.max)) * 0.5;
            // Its sides are the body's color, and its top what the shape mostly shows there.
            // Nothing sees it from below.
            mesh.paint(Material::Hull);
            mesh.motion = 0;
            for index in 0..4 {
                let next = (index + 1) % 4;
                mesh.face(&[bottom[index], bottom[next], top[next], top[index]], center);
            }
            mesh.paint(material_of(part.top & motion::MATERIAL_MASK));
            mesh.motion = part.top & motion::PULSE;
            mesh.face(&top, center);
        }
        // As a shape turns into its dot, each vertex goes to the dot's corner on its side of the
        // middle, so the boxes alone may not fill it. This speck does: unseen at the middle of
        // the shape, with a corner on every side, it grows into the whole dot.
        mesh.paint(Material::Trim);
        mesh.motion = 0;
        let speck = FAR_DOT_SPECK;
        let corners = [Vec3::new(-speck, -speck, self.top), Vec3::new(speck, -speck, self.top), Vec3::new(speck, speck, self.top), Vec3::new(-speck, speck, self.top)];
        mesh.face(&corners, Vec3::new(0.0, 0.0, self.top - 1.0));
    }
}

fn material_of(bits: u32) -> Material {
    match bits {
        1 => Material::Hull,
        2 => Material::Metal,
        3 => Material::Glow,
        4 => Material::Panel,
        5 => Material::Glass,
        6 => Material::Fire,
        _ => Material::Trim,
    }
}

/// Works out a shape's far model from its triangles: seen from above, the shape is cut into
/// `cells` by `cells` cells, and each one it covers enough of becomes a box as high as the
/// shape's top is there on average, painted on top with what shows most there. So a far model
/// keeps the shape's outline, bulk, and colors, at a few dozen triangles. Muzzle flashes, which
/// show only for a moment, are left out.
fn far_model(vertices: &[MeshVertex], indices: &[u32], cells: usize) -> FarModel {
    const MATERIALS: usize = Material::Fire as usize + 1;
    let cells = cells.max(1);
    let kept = || indices.as_chunks::<3>().0.iter().filter(|triangle| triangle.iter().all(|&index| vertices[index as usize].material & motion::FLASH == 0));
    let triangles: Vec<[Vec3; 3]> = kept().map(|triangle| triangle.map(|corner| Vec3::from(vertices[corner as usize].position))).collect();
    let kinds: Vec<u32> = kept().map(|triangle| vertices[triangle[0] as usize].material & (motion::MATERIAL_MASK | motion::PULSE)).collect();
    let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for point in triangles.iter().flatten() {
        low = low.min(*point);
        high = high.max(*point);
    }
    if triangles.is_empty() {
        return FarModel { boxes: Vec::new(), top: 0.0 };
    }
    let size = (high - low).max(Vec3::splat(1.0e-3));
    let cell_of = |point: Vec3| {
        let along = |value: f32, from: f32, span: f32| (((value - from) / span * cells as f32) as usize).min(cells - 1);
        along(point.y, low.y, size.y) * cells + along(point.x, low.x, size.x)
    };
    // What shows from above in each cell: how much, how high, and of which material.
    let mut cover = vec![0.0_f32; cells * cells];
    let mut height = vec![0.0_f32; cells * cells];
    let mut shown = vec![[[0.0_f32; 2]; MATERIALS]; cells * cells];
    const STEPS: usize = 8;
    for (corners, kind) in triangles.iter().zip(&kinds) {
        let facing = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        // Twice its area as seen from above, and only if it faces up.
        if facing.z <= 1.0e-7 {
            continue;
        }
        let samples = STEPS * (STEPS + 1) / 2;
        let share = facing.z * 0.5 / samples as f32;
        for row in 0..STEPS {
            for column in 0..STEPS - row {
                // The middles of a triangle of smaller triangles.
                let (u, v) = ((column as f32 + 1.0 / 3.0) / STEPS as f32, (row as f32 + 1.0 / 3.0) / STEPS as f32);
                let point = corners[0] + (corners[1] - corners[0]) * u + (corners[2] - corners[0]) * v;
                let cell = cell_of(point);
                cover[cell] += share;
                height[cell] += share * point.z;
                let material = ((kind & motion::MATERIAL_MASK) as usize).min(MATERIALS - 1);
                shown[cell][material][usize::from(kind & motion::PULSE != 0)] += share;
            }
        }
    }
    let cell_area = size.x * size.y / (cells * cells) as f32;
    let mut boxes = Vec::new();
    for cell in 0..cells * cells {
        if cover[cell] < cell_area * FAR_COVER {
            continue;
        }
        let (column, row) = (cell % cells, cell / cells);
        let edge = |index: usize, from: f32, span: f32| from + span * index as f32 / cells as f32;
        let top = (height[cell] / cover[cell]).max(low.z + size.z * 0.05);
        let mut most = (0_u32, 0.0_f32);
        for (material, by_pulse) in shown[cell].iter().enumerate() {
            for (pulsing, &area) in by_pulse.iter().enumerate() {
                if area > most.1 {
                    most = (material as u32 | if pulsing == 1 { motion::PULSE } else { 0 }, area);
                }
            }
        }
        boxes.push(FarBox { min: [edge(column, low.x, size.x), edge(row, low.y, size.y), low.z], max: [edge(column + 1, low.x, size.x), edge(row + 1, low.y, size.y), top], top: most.0 });
    }
    // A shape too thin to cover any cell is one box, all of it.
    if boxes.is_empty() {
        boxes.push(FarBox { min: low.to_array(), max: (low + size).to_array(), top: kinds.first().copied().unwrap_or(0) });
    }
    FarModel { boxes, top: high.z }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn shape_vertices(set: &MeshSet, shape: usize) -> Vec<MeshVertex> {
        set.indices[set.ranges[shape].start as usize..set.ranges[shape].end as usize]
            .iter()
            .map(|&index| set.vertices[index as usize])
            .collect()
    }

    /// A Directorate generator and extractor of the same tier never look alike: the generator's
    /// light rises to a crown high over its disc, and the extractor's stays low, in its bore and
    /// the rings round its spindle (Cody, 2026-12-11).
    #[test]
    fn directorate_generators_glow_high_and_extractors_low() {
        let set = MeshSet::build();
        let highest_glow = |shape: Shape| {
            shape_vertices(&set, shape as usize).iter().filter(|vertex| vertex.material & 0xff == Material::Glow as u32).map(|vertex| vertex.position[2]).fold(f32::MIN, f32::max)
        };
        for (extractor, generator) in [
            (Shape::SurveyExtractor, Shape::SurveyGenerator),
            (Shape::SurveyExtractorT2, Shape::SurveyGeneratorT2),
            (Shape::SurveyExtractorT3, Shape::SurveyGeneratorT3),
        ] {
            assert!(highest_glow(generator) > 0.4, "{generator:?}'s crown is lit");
            assert!(highest_glow(extractor) < 0.15, "{extractor:?}'s light stays low");
        }
        for (shared, own) in [(Shape::Extractor, Shape::SurveyExtractor), (Shape::GeneratorT3, Shape::SurveyGeneratorT3)] {
            assert_eq!(shared.survey_shape(), own);
        }
    }

    /// So with the Breakers': a generator's core stands lit to its crown, and an extractor's light
    /// stays down in its bore.
    #[test]
    fn breakers_generators_glow_high_and_extractors_low() {
        let set = MeshSet::build();
        let highest_glow = |shape: Shape| {
            shape_vertices(&set, shape as usize).iter().filter(|vertex| vertex.material & 0xff == Material::Glow as u32).map(|vertex| vertex.position[2]).fold(f32::MIN, f32::max)
        };
        for (extractor, generator) in [(Shape::Extractor, Shape::Generator), (Shape::ExtractorT2, Shape::GeneratorT2), (Shape::ExtractorT3, Shape::GeneratorT3)] {
            assert!(highest_glow(generator.breakers_shape()) > 0.4, "the Breakers' {generator:?} is lit to its crown");
            assert!(highest_glow(extractor.breakers_shape()) < 0.0, "the Breakers' {extractor:?}'s light stays low");
        }
    }

    /// A Breakers' factory builds on a floor as high as the shared one's, so that what it makes
    /// stands on it, and its silo's doors open as every silo's do.
    #[test]
    fn breakers_structures_work_as_the_shared_ones_do() {
        for shape in Shape::ALL {
            assert_eq!(shape.breakers_shape().bay_floor(), shape.bay_floor(), "{shape:?}'s floor");
            assert_eq!(shape.breakers_shape().has_doors(), shape.has_doors(), "{shape:?}'s doors");
        }
    }

    /// And so with the Directorate's.
    #[test]
    fn directorate_structures_work_as_the_shared_ones_do() {
        for shape in Shape::ALL {
            assert_eq!(shape.survey_shape().bay_floor(), shape.bay_floor(), "{shape:?}'s floor");
            assert_eq!(shape.survey_shape().has_doors(), shape.has_doors(), "{shape:?}'s doors");
        }
    }

    #[test]
    fn every_shape_exists_and_fits_in_its_box() {
        let set = MeshSet::build();
        assert_eq!(set.ranges.len(), Shape::COUNT);
        for (index, shape) in Shape::ALL.iter().enumerate() {
            let vertices = shape_vertices(&set, index);
            assert!(!vertices.is_empty(), "{shape:?} is empty");
            for vertex in vertices {
                for value in vertex.position {
                    assert!(value.abs() <= 0.5001, "{shape:?} leaves its box at {value}");
                }
            }
        }
    }

    #[test]
    fn triangles_face_the_way_their_normals_say() {
        let set = MeshSet::build();
        for (index, triangle) in set.indices.chunks(3).enumerate() {
            let at = |i: usize| Vec3::from(set.vertices[triangle[i] as usize].position);
            let facing = (at(1) - at(0)).cross(at(2) - at(0));
            let normal = Vec3::from(set.vertices[triangle[0] as usize].normal);
            let shape = set.ranges.iter().position(|range| range.contains(&(index as u32 * 3))).map(|shape| Shape::ALL[shape]);
            assert!(facing.dot(normal) >= -1e-5, "triangle {triangle:?} of {shape:?} faces against its normal");
        }
    }

    #[test]
    fn no_two_shapes_are_the_same() {
        let set = MeshSet::build();
        for first in 0..Shape::COUNT {
            for second in first + 1..Shape::COUNT {
                assert_ne!(shape_vertices(&set, first), shape_vertices(&set, second), "{:?} and {:?} match", Shape::ALL[first], Shape::ALL[second]);
            }
        }
    }

    /// Every muzzle is in its shape's box, and a barrel's is out along it from the pivot it is
    /// raised about, forward and no more than a little below level, so that raising it to aim
    /// swings its tip up and round where it fires from.
    #[test]
    fn every_muzzle_is_at_the_tip_of_its_barrel() {
        for shape in Shape::ALL {
            for muzzle in muzzles(shape) {
                assert!(
                    muzzle.at.iter().all(|axis| axis.abs() <= 0.5 + 1e-4),
                    "{shape:?}'s muzzle {:?} leaves its box",
                    muzzle.at
                );
                if muzzle.hinge == muzzle.at {
                    continue;
                }
                let (along, up) = (
                    muzzle.at[1] - muzzle.hinge[1],
                    muzzle.at[2] - muzzle.hinge[2],
                );
                assert!(
                    along > 0.0,
                    "{shape:?}'s muzzle {:?} is not ahead of its pivot {:?}",
                    muzzle.at,
                    muzzle.hinge
                );
                assert!(
                    up > -0.2 * along,
                    "{shape:?}'s barrel points down from {:?} to {:?}",
                    muzzle.hinge,
                    muzzle.at
                );
                // Raised to its own pitch, as the shader raises it, it stays where it is.
                let raised = muzzle.raised(0.0);
                assert!((0..3).all(|axis| (raised[axis] - muzzle.at[axis]).abs() < 1e-5));
            }
        }
    }

    /// Instances are batched by `shape as usize`, in the order of `Shape::ALL`.
    #[test]
    fn all_shapes_are_listed_in_order() {
        for (index, shape) in Shape::ALL.iter().enumerate() {
            assert_eq!(*shape as usize, index, "{shape:?} is out of place in Shape::ALL");
        }
    }

    /// Where each of a shape's legs turns, in ten-thousandths of its box, for tests elsewhere.
    pub fn leg_pivots(shape: Shape) -> Vec<[i32; 3]> {
        let set = MeshSet::build();
        shape_vertices(&set, shape as usize).iter().filter(|vertex| vertex.material & motion::SWING != 0).map(|vertex| vertex.pivot.map(|axis| (axis * 10_000.0).round() as i32)).collect()
    }

    /// Which materials a shape uses, for tests elsewhere.
    pub fn materials(set: &MeshSet, shape: Shape) -> Vec<Material> {
        let mut found = Vec::new();
        for vertex in shape_vertices(set, shape as usize) {
            let material = Material::ALL[(vertex.material & motion::MATERIAL_MASK) as usize];
            if !found.contains(&material) {
                found.push(material);
            }
        }
        found
    }

    /// The side of a `view`, in pixels.
    pub const VIEW_SIDE: usize = 96;

    /// A shape drawn as the camera sees it, looking north and tilted down by `pitch` degrees
    /// (90 is straight down), without perspective: each pixel holds the material nearest the
    /// eye there, if any. `parts` are drawn together, as a unit's base and the part on it are,
    /// each turned by its angle in radians about the vertical, then moved by its offset in
    /// shares of the box. The view spans -0.8 to 0.8 of the shape's box either way, so that
    /// nothing tilted leaves it.
    pub fn view(
        set: &MeshSet,
        parts: &[(Shape, f32, [f32; 3], f32)],
        pitch: f32,
    ) -> Vec<Option<Material>> {
        let (sin, cos) = pitch.to_radians().sin_cos();
        let mut depth = vec![f32::MAX; VIEW_SIDE * VIEW_SIDE];
        let mut seen = vec![None; VIEW_SIDE * VIEW_SIDE];
        let span = 0.8_f32;
        for &(shape, turn, [dx, dy, dz], scale) in parts {
            let (turn_sin, turn_cos) = turn.sin_cos();
            let range = set.ranges[shape as usize].clone();
            for triangle in set.indices[range.start as usize..range.end as usize].chunks(3) {
                let corners: Vec<(f32, f32, f32)> = triangle
                    .iter()
                    .map(|&index| {
                        let [x, y, z] = set.vertices[index as usize]
                            .position
                            .map(|axis| axis * scale);
                        let (x, y) = (
                            x * turn_cos - y * turn_sin + dx,
                            x * turn_sin + y * turn_cos + dy,
                        );
                        let z = z + dz;
                        // Screen right is +X, screen up is north and up tilted, depth runs away from the eye.
                        let (up, away) = (y * sin + z * cos, y * cos - z * sin);
                        (((x + span) / (2.0 * span)) * VIEW_SIDE as f32, ((span - up) / (2.0 * span)) * VIEW_SIDE as f32, away)
                    })
                    .collect();
                let material = Material::ALL[(set.vertices[triangle[0] as usize].material & motion::MATERIAL_MASK) as usize];
                let (a, b, c) = (corners[0], corners[1], corners[2]);
                let area = (b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1);
                if area.abs() < 1e-9 {
                    continue;
                }
                let (left, right) = (a.0.min(b.0).min(c.0).floor().max(0.0) as usize, (a.0.max(b.0).max(c.0).ceil() as usize).min(VIEW_SIDE - 1));
                let (top, bottom) = (a.1.min(b.1).min(c.1).floor().max(0.0) as usize, (a.1.max(b.1).max(c.1).ceil() as usize).min(VIEW_SIDE - 1));
                for py in top..=bottom {
                    for px in left..=right {
                        let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
                        let w0 = ((b.0 - x) * (c.1 - y) - (c.0 - x) * (b.1 - y)) / area;
                        let w1 = ((c.0 - x) * (a.1 - y) - (a.0 - x) * (c.1 - y)) / area;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                            continue;
                        }
                        let away = w0 * a.2 + w1 * b.2 + w2 * c.2;
                        let at = py * VIEW_SIDE + px;
                        if away < depth[at] {
                            depth[at] = away;
                            seen[at] = Some(material);
                        }
                    }
                }
            }
        }
        seen
    }

    /// The most triangles one shape may have, so that a crowd of units stays cheap to draw. Raised
    /// from 1,200 on 2026-11-23, when round parts were given more sides, and from 1,600 on
    /// 2026-12-22, when faces were cut so that their edges catch the light. The Breakers' T3
    /// fabricator, a building of which a base has a few, is the only one over 1,800.
    const TRIANGLE_BUDGET: u32 = 2_200;

    /// The most one shape of a T4 unit may have. A match sees one or two of them at a time, never a
    /// crowd, and each stands as large on the screen as a base's building (2026-12-30).
    const T4_TRIANGLE_BUDGET: u32 = 3_000;
    const T4_SHAPES: [Shape; 14] = [
        Shape::SurveyEcliptic,
        Shape::RampartHull,
        Shape::RampartCitadel,
        Shape::BreakersCourser,
        Shape::BreakersCleaver,
        Shape::BreakersCleaverLegs,
        Shape::SurveyIsobath,
        Shape::SurveyIsobathLegs,
        Shape::BombardKeep,
        Shape::BombardGun,
        Shape::SurveyIsochroneRings,
        Shape::SurveyIsochroneGun,
        Shape::BreakersRiveterWorks,
        Shape::BreakersRiveterGun,
    ];

    #[test]
    fn every_shape_keeps_to_its_triangle_budget() {
        let set = MeshSet::build();
        let triangles = |shape: Shape| (set.ranges[shape as usize].end - set.ranges[shape as usize].start) / 3;
        let over: Vec<(Shape, u32)> = Shape::ALL.into_iter().map(|shape| (shape, triangles(shape))).filter(|(shape, triangles)| *triangles > if T4_SHAPES.contains(shape) { T4_TRIANGLE_BUDGET } else { TRIANGLE_BUDGET }).collect();
        assert!(over.is_empty(), "over their budget of triangles: {over:?}");
    }

    #[test]
    fn every_vertex_has_a_known_material() {
        let set = MeshSet::build();
        assert!(set.vertices.iter().all(|vertex| vertex.material & motion::MATERIAL_MASK <= Material::Fire as u32));
    }

    /// Only glowing parts flash or pulse, and a flash never shows until a gun fires.
    #[test]
    fn flashes_and_pulses_are_glowing_parts() {
        let set = MeshSet::build();
        for vertex in &set.vertices {
            if vertex.material & (motion::FLASH | motion::PULSE) != 0 {
                assert_eq!(vertex.material & motion::MATERIAL_MASK, Material::Glow as u32);
            }
        }
        let walking: Vec<_> = Shape::ALL.into_iter().filter(|shape| shape.walks()).collect();
        for (index, shape) in Shape::ALL.into_iter().enumerate() {
            // Legs swing as a unit walks; anything else that moves, spinning or rocking, does so
            // at its spin rate, and nothing moves without one or the other to drive it.
            let swings = shape_vertices(&set, index).iter().any(|vertex| vertex.material & motion::SWING != 0);
            let spins = shape_vertices(&set, index).iter().any(|vertex| vertex.material & (motion::SPIN | motion::SLIDE) != 0);
            if walking.contains(&shape) {
                assert!(swings, "{shape:?} walks, so its legs swing");
            } else {
                assert_eq!(spins || swings, shape.spin_rate().is_some(), "{shape:?} moves only if it has a spin rate");
            }
        }
    }

    #[test]
    fn units_cast_shadows_but_markers_and_domes_do_not() {
        for shape in [Shape::Commander, Shape::Tank, Shape::Factory, Shape::Battleship, Shape::Gunship, Shape::Tree, Shape::Cube] {
            assert!(shape.casts_shadow(), "{shape:?} should cast a shadow");
        }
        for shape in [Shape::Dome, Shape::SelectionRing, Shape::SelectionBox, Shape::Shell] {
            assert!(!shape.casts_shadow(), "{shape:?} should not cast a shadow");
        }
    }

    fn far_vertices(set: &MeshSet, shape: usize) -> Vec<MeshVertex> {
        set.indices[set.far_ranges[shape].start as usize..set.far_ranges[shape].end as usize].iter().map(|&index| set.vertices[index as usize]).collect()
    }

    /// A far model is there to save work, so each is a small fraction of its shape, and the
    /// shapes that fill armies and bases all have one.
    #[test]
    fn the_shader_walks_as_the_legs_are_built() {
        let shader = include_str!("shaders.wgsl");
        assert!(shader.contains(&format!("const SWING_ANGLE: f32 = {SWING_ANGLE};")));
        assert!(shader.contains(&format!("const FOOT_LIFT: f32 = {FOOT_LIFT};")));
        assert!(shader.contains(&format!("const TROT_REACH: f32 = {TROT_REACH};")));
        assert!(shader.contains(&format!("const TROT: u32 = {}u;", motion::TROT)));
        assert!(shader.contains(&format!("const TREAD_LINKS: f32 = {:.1};", crate::render::ride::LINKS)));
        assert!(shader.contains(&format!("const TREAD: u32 = {}u;", motion::TREAD)));
        assert!(shader.contains(&format!("const SWAY: u32 = {}u;", motion::SWAY)));
        assert!(shader.contains(&format!("const SLIDE: u32 = {}u;", motion::SLIDE)));
        assert!(shader.contains(&format!("const WEAR_SHIFT: u32 = {}u;", motion::WEAR_SHIFT)));
        assert!(shader.contains(&format!("const MARKS_MOBILE: u32 = {}u;", super::super::instances::MARKS_MOBILE)));
        assert!(shader.contains(&format!("const MARKS_HEALTH_SHIFT: u32 = {}u;", super::super::instances::MARKS_HEALTH_SHIFT)));
        for (name, value) in [("NONE", wear::NONE), ("GROUND", wear::GROUND), ("SEA", wear::SEA), ("SEAMS", wear::SEAMS)] {
            assert!(shader.contains(&format!("const WEAR_{name}: u32 = {value}u;")), "WEAR_{name}");
        }
    }

    /// A faction's second color, and a hull's dark sides, are darker than any player's color as painted,
    /// so that nobody takes a Garrison unit's copper for an orange player's (2026-12-30).
    #[test]
    fn liveries_are_darker_than_every_players_color() {
        let shader = include_str!("shaders.wgsl");
        let number = |text: &str| text.trim().parse::<f32>().expect("a number");
        let after = |name: &str| shader.split_once(&format!("const {name}")).unwrap_or_else(|| panic!("no {name}")).1.split_once(';').expect("it ends").0;
        let light = |[red, green, blue]: [f32; 3]| red * 0.2126 + green * 0.7152 + blue * 0.0722;
        let deeper = number(after("TEAM_PAINT_DEEPER: f32 = "));
        let linear = |channel: f32| if channel <= 0.04045 { channel / 12.92 } else { ((channel + 0.055) / 1.055).powf(2.4) };
        let players = crate::player_colors::BLUE_SIDE.iter().chain(&crate::player_colors::RED_SIDE);
        let darkest = players.map(|player| light(player.trim.map(linear)) * deeper).fold(f32::MAX, f32::min);
        for name in ["GARRISON_SIDE", "GARRISON_COPPER", "BREAKERS_SIDE", "BREAKERS_PLUM"] {
            let inside = after(&format!("{name}: vec3<f32> = vec3<f32>(")).trim_end_matches(')').split(',').map(number).collect::<Vec<_>>();
            assert!(light([inside[0], inside[1], inside[2]]) < darkest, "{name} is as light as a player's color ({darkest})");
        }
        assert!(shader.contains(&format!("const STYLE_BREAKERS: u32 = {}u;", super::super::instances::STYLE_BREAKERS)));
    }

    #[test]
    fn leg_lengths_match_the_legs() {
        let set = MeshSet::build();
        for shape in Shape::ALL.into_iter().filter(|shape| shape.walks()) {
            let range = &set.ranges[shape as usize];
            let legs: Vec<&MeshVertex> = set.indices[range.start as usize..range.end as usize].iter().map(|&index| &set.vertices[index as usize]).filter(|vertex| vertex.material & motion::SWING != 0).collect();
            let hip = legs.iter().map(|vertex| vertex.pivot[2]).fold(f32::MIN, f32::max);
            let sole = legs.iter().map(|vertex| vertex.position[2]).fold(f32::MAX, f32::min);
            assert!((hip - sole - shape.leg_length()).abs() < 0.02, "{shape:?}: legs {} long, said {}", hip - sole, shape.leg_length());
        }
    }

    #[test]
    fn mid_models_drop_only_small_plain_parts() {
        let set = MeshSet::build();
        assert_eq!(set.mid_ranges.len(), Shape::COUNT);
        let triangles = |range: &std::ops::Range<u32>| -> Vec<[u32; 3]> { set.indices[range.start as usize..range.end as usize].as_chunks::<3>().0.to_vec() };
        let (mut full_total, mut mid_total, mut with_one) = (0, 0, 0);
        for (index, shape) in Shape::ALL.iter().enumerate() {
            let (full, mid) = (triangles(&set.ranges[index]), triangles(&set.mid_ranges[index]));
            full_total += full.len();
            mid_total += mid.len();
            if set.mid_ranges[index] == set.ranges[index] {
                continue;
            }
            with_one += 1;
            assert!(mid.len() < full.len(), "{shape:?}'s mid model is no smaller");
            assert!(mid.iter().all(|triangle| full.contains(triangle)), "{shape:?}'s mid model has triangles of its own");
            for triangle in full.iter().filter(|triangle| !mid.contains(triangle)) {
                let vertex = &set.vertices[triangle[0] as usize];
                let kind = vertex.material & motion::MATERIAL_MASK;
                assert!(kind != Material::Trim as u32 && (kind != Material::Glow as u32 || vertex.material & motion::DETAIL != 0), "{shape:?}'s mid model drops team color or glow");
                assert!(vertex.material & motion::FLASH == 0, "{shape:?}'s mid model drops a muzzle flash");
            }
            // Never the bulk of a shape: a mid model is the same silhouette.
            assert!(mid.len() * 4 >= full.len(), "{shape:?}'s mid model keeps only {} of {} triangles", mid.len(), full.len());
        }
        eprintln!("mid models: {with_one} shapes, {mid_total} of {full_total} triangles");
        assert!(with_one * 3 > Shape::COUNT, "only {with_one} shapes have mid models");
    }

    #[test]
    fn far_models_are_a_fraction_of_their_shapes() {
        let set = MeshSet::build();
        assert_eq!(set.far_ranges.len(), Shape::COUNT);
        let most = (FAR_CELLS * FAR_CELLS * 10 + 2) as u32;
        let mut with_one = 0;
        for (index, shape) in Shape::ALL.iter().enumerate() {
            let (full, far) = (&set.ranges[index], &set.far_ranges[index]);
            if far == full {
                assert!((full.end - full.start) / 3 < most * FAR_SAVING, "{shape:?} has {} triangles and no far model", (full.end - full.start) / 3);
                continue;
            }
            with_one += 1;
            let triangles = (far.end - far.start) / 3;
            assert!(triangles <= most, "{shape:?}'s far model has {triangles} triangles");
            assert!(triangles * FAR_SAVING <= (full.end - full.start) / 3, "{shape:?}'s far model saves too little");
        }
        assert!(with_one * 2 > Shape::COUNT, "only {with_one} shapes have far models");
        for shape in [Shape::Cruiser, Shape::TankHull, Shape::Factory, Shape::Battleship, Shape::Gunship, Shape::Commander] {
            assert_ne!(set.far_ranges[shape as usize], set.ranges[shape as usize], "{shape:?} should have a far model");
        }
    }

    /// A far model stands where its shape does: inside the shape's own bounds, reaching most of
    /// the way across them, so that a unit keeps its place, size, and proportions as it shrinks.
    #[test]
    fn a_far_model_keeps_its_shapes_place_and_size() {
        let set = MeshSet::build();
        for (index, shape) in Shape::ALL.iter().enumerate() {
            if set.far_ranges[index] == set.ranges[index] {
                continue;
            }
            let bounds = |vertices: &[MeshVertex]| {
                let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
                for vertex in vertices.iter().filter(|vertex| vertex.material & motion::FLASH == 0) {
                    low = low.min(Vec3::from(vertex.position));
                    high = high.max(Vec3::from(vertex.position));
                }
                (low, high)
            };
            let (low, high) = bounds(&shape_vertices(&set, index));
            let (far_low, far_high) = bounds(&far_vertices(&set, index));
            for axis in 0..3 {
                assert!(far_low[axis] >= low[axis] - 1e-4 && far_high[axis] <= high[axis] + 1e-4, "{shape:?}'s far model leaves its shape's bounds on axis {axis}");
            }
            // Seen from above it covers at least a third of the shape's width and length.
            for axis in 0..2 {
                assert!(far_high[axis] - far_low[axis] >= (high[axis] - low[axis]) / 3.0 - 1e-4, "{shape:?}'s far model is too small on axis {axis}");
            }
        }
    }

    /// A far model shows its shape's colors: where the shape shows team color from above, so
    /// does its far model, and its sides are the body's color.
    #[test]
    fn a_far_model_shows_its_shapes_colors() {
        let set = MeshSet::build();
        for (index, shape) in Shape::ALL.iter().enumerate() {
            if set.far_ranges[index] == set.ranges[index] {
                continue;
            }
            let far = far_vertices(&set, index);
            let kinds = |vertices: &[MeshVertex]| {
                let mut seen = [false; Material::Fire as usize + 1];
                for vertex in vertices.iter().filter(|vertex| vertex.normal[2] > 0.5 && vertex.material & motion::FLASH == 0) {
                    seen[(vertex.material & motion::MATERIAL_MASK) as usize] = true;
                }
                seen
            };
            let (own, shown) = (kinds(&shape_vertices(&set, index)), kinds(&far));
            for material in 0..=Material::Fire as usize {
                // (Team color is always there, in the speck that grows into the dot.)
                assert!(!shown[material] || own[material] || material == Material::Trim as usize, "{shape:?}'s far model shows a material its shape does not show from above: {material}");
            }
            assert!(far.iter().filter(|vertex| vertex.normal[2].abs() < 0.5).all(|vertex| vertex.material & motion::MATERIAL_MASK == Material::Hull as u32), "{shape:?}'s far model's sides are the body's color");
            assert!(far.iter().all(|vertex| vertex.material & (motion::SPIN | motion::SWING | motion::RECOIL | motion::FLASH) == 0), "{shape:?}'s far model has nothing that moves");
        }
    }

    /// A far model turns into the same dot its shape does: it has a corner in every quarter, and
    /// one face whose corners are in all four, which grows into the whole square.
    #[test]
    fn every_far_model_fills_a_dot() {
        let set = MeshSet::build();
        for (index, shape) in Shape::ALL.iter().enumerate() {
            if set.far_ranges[index] == set.ranges[index] {
                continue;
            }
            let range = set.far_ranges[index].clone();
            let indices = &set.indices[range.start as usize..range.end as usize];
            // The last face added is the speck: two triangles over the four corners.
            let speck: Vec<[f32; 3]> = indices[indices.len() - 6..].iter().map(|&vertex| set.vertices[vertex as usize].position).collect();
            for (x_sign, y_sign) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                assert!(speck.iter().any(|corner| corner[0] * x_sign > 0.0 && corner[1] * y_sign > 0.0), "{shape:?}'s far model has no corner in quarter ({x_sign}, {y_sign})");
            }
            assert!(speck.iter().all(|corner| corner[0].abs() <= FAR_DOT_SPECK && corner[1].abs() <= FAR_DOT_SPECK), "{shape:?}'s speck is too small to see");
        }
    }

    /// How a far model is worked out, on a shape simple enough to check by hand: one box for
    /// each cell the shape covers, as high as the shape is there, topped with its color there.
    #[test]
    fn a_far_model_is_one_box_for_each_cell_its_shape_covers() {
        let mut mesh = MeshBuilder::default();
        // An L: a long bar along the left, and a foot at the front right.
        mesh.paint(Material::Hull);
        mesh.block([-0.5, -0.5, -0.5], [-0.2, 0.5, 0.0]);
        mesh.paint(Material::Trim);
        mesh.block([-0.2, 0.2, -0.5], [0.5, 0.5, -0.2]);
        let model = far_model(&mesh.vertices, &mesh.indices, 3);
        // The bar fills the left column of three cells, and the foot the other two at the front.
        assert_eq!(model.boxes.len(), 5, "{:?}", model.boxes.iter().map(|part| (part.min, part.max)).collect::<Vec<_>>());
        let at = |x: f32, y: f32| model.boxes.iter().find(|part| part.min[0] < x && x < part.max[0] && part.min[1] < y && y < part.max[1]);
        let bar = at(-0.4, 0.0).expect("the bar");
        assert!((bar.max[2] - 0.0).abs() < 1e-3 && bar.top == Material::Hull as u32, "as high as the bar, and its color");
        let foot = at(0.3, 0.4).expect("the foot");
        assert!((foot.max[2] + 0.2).abs() < 1e-3 && foot.top == Material::Trim as u32, "as high as the foot, and its color");
        assert!(at(0.3, -0.3).is_none(), "nothing where the shape is not");
        assert_eq!(model.triangles(), 52);
    }

    /// When zoomed out, each vertex moves to a corner of a dot based on its quadrant, so a shape
    /// needs vertices in every quadrant to fill the dot.
    #[test]
    fn every_shape_can_fill_a_dot() {
        let set = MeshSet::build();
        for (index, shape) in Shape::ALL.iter().enumerate() {
            // A muzzle flash is drawn only close up, and never as a dot.
            if *shape == Shape::MuzzleFlash {
                continue;
            }
            let vertices = shape_vertices(&set, index);
            for (x_sign, y_sign) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let found = vertices.iter().any(|vertex| vertex.position[0] * x_sign > 0.0 && vertex.position[1] * y_sign > 0.0);
                assert!(found, "{shape:?} has nothing in quadrant ({x_sign}, {y_sign})");
            }
        }
    }
}
