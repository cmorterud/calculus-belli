// Names for people who meet as strangers, in Quick Match: two words, each from a list here. Nobody's
// typing reaches the other player, so there is nothing to filter. A page keeps its player's name as
// the two words' places in the lists, so add words at the ends only.
//
// Before adding one, read it beside every word of the other list. At most 6 letters, as the score
// panel has room for about 12.

const FIRST = (
  "Amber Ashen Autumn Azure Basalt Birch Bright Brisk Bronze Calm Cedar Chalk Clear Cobalt " +
  "Copper Coral Dawn Dusty Early Ember Fabled Far Fern Flint Fresh Frosty Garnet Gentle " +
  "Golden Hazel Hidden Humble Indigo Iron Jade Keen Late Lofty Lone Lucky Lunar Maple Marble " +
  "Marsh Mellow Merry Mighty Misty Modest Mossy Nimble Noble Oaken Ochre Olive Opal Pearl " +
  "Pewter Pine Placid Polar Quartz Quick Quiet Rapid River Rustic Sandy Serene Silent Silver " +
  "Slate Snowy Solar Spruce Starry Steady Steel Still Stone Stormy Summer Sunny Swift Tidal " +
  "Timber Topaz Umber Upland Violet Vivid Warm Willow Windy Winter Wise Zinc"
).split(" ");

const SECOND = (
  "Anchor Anvil Arrow Atlas Badger Beacon Bison Bridge Brook Cairn Canyon Castle Cliff Comet " +
  "Condor Crane Curlew Delta Falcon Ferry Finch Fjord Forge Fox Galaxy Gecko Geyser Glade " +
  "Grove Harbor Hare Hawk Heron Hill Ibex Ibis Island Jay Jetty Kite Lark Lynx Magpie Marten " +
  "Meadow Mesa Meteor Moose Moth Nebula Newt Oasis Orbit Orca Osprey Otter Owl Oyster Parrot " +
  "Petrel Pilot Planet Plover Prism Puffin Quarry Quill Raven Reef Ridge Robin Rocket Rook " +
  "Sail Signal Spire Stork Summit Swan Tern Tiger Toucan Tower Trail Tulip Valley Vector Vole " +
  "Walrus Wharf Wren Zenith Zephyr"
).split(" ");

/** A name, as its words' places in the two lists. */
export type Words = [number, number];

/** What a page says its player's name is, if there is such a name. */
export function wordsOf(asked: unknown): Words | undefined {
  if (!Array.isArray(asked) || asked.length !== 2) return undefined;
  const [first, second] = asked;
  return Number.isInteger(first) && Number.isInteger(second) && first in FIRST && second in SECOND ? [first, second] : undefined;
}

/** A name at random, other than this one. */
export function anyWords(but?: Words): Words {
  const pick = (list: string[]) => Math.floor(Math.random() * list.length);
  let words: Words;
  do words = [pick(FIRST), pick(SECOND)];
  while (but && nameOf(words) === nameOf(but));
  return words;
}

export function nameOf([first, second]: Words): string {
  return `${FIRST[first]} ${SECOND[second]}`;
}
