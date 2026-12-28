// Package world generates and queries the tile map: zones and biomes, a river,
// towns with buildings, roads and bridges, procedural dungeons, and gatherable
// resource nodes (trees, rocks, ores), which also block movement while alive.
package world

import (
	"math"
	"strings"

	"github.com/villetacore/wildforge/server/internal/content"
)

// LayoutVersion changes when persistent surface coordinates are regenerated.
const LayoutVersion = 3

type Terrain uint8

const (
	Grass Terrain = iota
	Water
	Sand
	Forest
	Road
	Rocky
	Wall
	DungeonFloor
	Portal
	Chest
	Snow
	Swamp
	Ash
	Cobble
	Building
	Lava
	Bridge
	CityWall
	Heather
	Taiga
	Steppe
	Clay
	Pebble
)

var terrainNames = map[string]Terrain{
	"grass": Grass, "water": Water, "sand": Sand, "forest": Forest, "road": Road, "rocky": Rocky,
	"snow": Snow, "swamp": Swamp, "ash": Ash, "cobble": Cobble,
	"heather": Heather, "taiga": Taiga, "steppe": Steppe, "clay": Clay, "pebble": Pebble,
}

func gatherable(t Terrain) bool {
	switch t {
	case Grass, Sand, Forest, Rocky, Snow, Swamp, Ash, Heather, Taiga, Steppe, Clay, Pebble:
		return true
	}
	return false
}

// TownInfo describes a settlement: a safe zone without monsters or resources.
type TownInfo struct {
	Name    string  `json:"name"`
	Zone    int     `json:"zone"`
	X       float64 `json:"x"`
	Y       float64 `json:"y"`
	R       float64 `json:"r"`
	Style   string  `json:"style"`
	Faction string  `json:"faction"`
}

type World struct {
	Heights    []float64
	Portals    []PortalLink
	Size       int
	Terrain    []Terrain
	Nodes      []uint8 // resource kind per tile, 1-based index into content resources, 0 = none
	Charges    []int   // remaining gathers per node; 0 = depleted
	Zone       []uint8 // zone index per tile
	SpawnX     float64
	SpawnY     float64
	Structures []Structure
	NPCSpots   []NPCSpot
	Towns      []TownInfo
	Dungeons   []*Dungeon
	POIs       []POI
	Waystones  []Waystone

	pack *content.Pack
	seed uint32
}

func smoothstep(t float64) float64 {
	t = math.Max(0, math.Min(1, t))
	return t * t * (3 - 2*t)
}

// ridged noise in [0, 1]: sharp crests instead of round blobs.
func ridged(x, y float64, seed uint32) float64 {
	n := FBM(x, y, seed)
	r := 1 - math.Abs(n*2-1)
	return r * r
}

// Generate builds the continent from noise, carves the river, lays out towns
// and roads, digs the dungeons and scatters resource nodes according to the
// spawn rules in the content pack.
func Generate(seed uint32, pack *content.Pack) *World {
	n := pack.World.Size
	w := &World{
		Size: n, Terrain: make([]Terrain, n*n), Nodes: make([]uint8, n*n), Charges: make([]int, n*n),
		Zone: make([]uint8, n*n), pack: pack, seed: seed,
	}
	scale := float64(n) / 256 // keep feature sizes similar for other map sizes
	for y := 0; y < n; y++ {
		for x := 0; x < n; x++ {
			fx, fy := float64(x)/scale, float64(y)/scale
			field := landDistance(float64(x), float64(y), float64(n), seed)
			rough := FBM(fx/36, fy/36, seed)
			e := .32 + field*2.35 + (rough-.5)*.025
			z := w.zoneAt(x, y)
			w.Zone[y*n+x] = uint8(z)
			moist := FBM(fx/32+500, fy/32+500, seed^0xBEEF)
			rock := FBM(fx/16+900, fy/16+900, seed^0xC0DE)
			t := Grass
			switch {
			case e < 0.32:
				t = Water
			case e < 0.355:
				t = Sand
				if pack.Zones[z].Biome == "snow" {
					t = Rocky
				}
			default:
				t = biomeTerrain(pack.Zones[z].Biome, e, moist, rock, float64(x), float64(y), seed)
			}
			w.Terrain[y*n+x] = t
		}
	}
	w.carveWaterways()
	w.reserveSurfaceSlots()
	w.placeTowns()
	w.layRoads()
	w.buildTowns()
	w.placeTownWaystones()
	w.generateDungeons(seed)
	w.placePOIs()
	w.linkPOIEntrances(seed)
	w.placeRoadNPCs()
	w.scatterNodes()
	w.settleSpots()
	w.generateHeights(seed)
	return w
}

func biomeTerrain(biome string, e, moist, rock, x, y float64, seed uint32) Terrain {
	crest := ridged(x/22, y/22, seed^0x81D6E)
	switch biome {
	case "forest":
		if crest > 0.72 {
			return Rocky
		}
		if FBM(x/16, y/16, seed^0x61AD) > 0.7 {
			return Grass
		}
		return Forest
	case "snow":
		if crest > 0.48 {
			return Rocky
		}
		return Snow
	case "ash":
		if lavaVein(x, y, seed) > 0.72 {
			return Lava
		}
		if crest > 0.6 || rock > 0.7 {
			return Rocky
		}
		return Ash
	case "swamp":
		if waterway(x, y, seed) > 0.62 {
			return Water
		}
		if moist > 0.62 {
			return Forest
		}
		return Swamp
	case "desert":
		if crest > 0.78 {
			return Rocky
		}
		oasis := FBM(x/50, y/50, seed^0x0A51)
		if oasis > 0.8 && FBM(x/12, y/12, seed^0x0A52) > 0.58 {
			return Grass
		}
		return Sand
	case "coast":
		if e < 0.40 {
			return Pebble
		}
		if crest > 0.7 {
			return Rocky
		}
		if moist > 0.58 {
			return Grass
		}
		return Pebble
	case "taiga":
		if crest > 0.62 {
			return Rocky
		}
		if moist < 0.38 {
			return Snow
		}
		if FBM(x/18, y/18, seed^0x7A16) > 0.74 {
			return Heather
		}
		return Taiga
	case "highland":
		if crest > 0.55 {
			return Rocky
		}
		if moist > 0.64 {
			return Forest
		}
		return Heather
	case "savanna":
		if crest > 0.8 {
			return Rocky
		}
		if moist > 0.7 {
			return Grass
		}
		if FBM(x/20, y/20, seed^0x5A7A) > 0.78 {
			return Sand
		}
		return Steppe
	case "badlands":
		if lavaVein(x, y, seed^0xBAD) > 0.86 {
			return Rocky
		}
		if crest > 0.5 || rock > 0.62 {
			return Clay
		}
		return Sand
	default: // meadow
		grove := FBM(x/24+3*FBM(x/8, y/8, seed), y/24, seed^0x6907)
		if grove > 0.66 {
			return Forest
		}
		if crest > 0.82 && e > 0.5 {
			return Rocky
		}
	}
	return Grass
}

// lavaVein is a few warped cracks, not scattered round pools.
func lavaVein(x, y float64, seed uint32) float64 {
	n := FBM(x/34, y/34, seed^0x1A7A)
	d := math.Abs(math.Sin(x/21 + n*6 + 1.7*math.Sin(y/27)))
	return 1 - smoothstep(d/0.07)
}

// waterway is a braided channel through the mire.
func waterway(x, y float64, seed uint32) float64 {
	n := FBM(x/40, y/40, seed^0x51A9)
	d := math.Abs(math.Sin(y/26 + n*6.5 + math.Sin(x/18)))
	return 1 - smoothstep(d/0.16)
}

// zoneAt follows the peninsulas: each realm hugs its own coast, and the
// borders wander instead of sitting on smooth circles around the towns.
func (w *World) zoneAt(x, y int) int {
	n := float64(w.Size)
	fx := float64(x)/n + (FBM(float64(x)/70, float64(y)/70, w.seed^0xA11CE)-0.5)*0.06
	fy := float64(y)/n + (FBM(float64(x)/70+30, float64(y)/70, w.seed^0xB0AD)-0.5)*0.06
	heart := math.Hypot(fx-0.5, fy-0.5)
	river := math.Abs(float64(x)-w.RiverX(y)) / n
	best, bestS := 0, -1e9
	for i, z := range w.pack.Zones {
		d := math.Hypot(fx-z.CX, fy-z.CY)
		score := -d * 1.2
		switch z.Biome {
		case "snow":
			score += 0.34 * (1 - smoothstep((fy-0.02)/0.22))
		case "forest":
			score += 0.22 * (1 - smoothstep((fx-0.08)/0.3)) * (1 - smoothstep((fy-0.05)/0.4))
		case "ash":
			score += 0.32 * smoothstep((fx-0.62)/0.14)
		case "swamp":
			score += 0.26 * (1 - smoothstep(fx/0.42)) * smoothstep((fy-0.5)/0.14)
		case "desert":
			score += 0.28 * smoothstep((fy-0.6)/0.14) * smoothstep((fx-0.4)/0.18)
		case "coast":
			score += 0.34 * (1 - smoothstep(fx/0.28)) * (1 - smoothstep(math.Abs(fy-0.5)/0.22))
		case "taiga":
			score += 0.3 * (1 - smoothstep((fy-0.04)/0.2)) * (1 - smoothstep(math.Abs(fx-0.4)/0.22))
		case "highland":
			score += 0.3 * smoothstep((fx-0.62)/0.12) * (1 - smoothstep((fy-0.08)/0.22))
		case "savanna":
			score += 0.28 * smoothstep((fy-0.62)/0.12) * (1 - smoothstep(math.Abs(fx-0.42)/0.2))
		case "badlands":
			score += 0.3 * smoothstep((fx-0.68)/0.12) * smoothstep((fy-0.52)/0.12)
		default:
			score += 0.22 * (1 - smoothstep(river/0.05))
			score += 0.2 * (1 - smoothstep(d/0.25))
		}
		if z.Town.Style == "capital" {
			score += 0.75 * (1 - smoothstep(heart/0.16))
		} else {
			score -= 0.9 * (1 - smoothstep(heart/0.13))
		}
		score += (FBM(float64(x)/48+float64(i)*19, float64(y)/48, w.seed^uint32(0x2077+i*31)) - 0.5) * 0.14
		if score > bestS {
			best, bestS = i, score
		}
	}
	return best
}

// Keep the off-map dungeon rectangles and a ring of sea outside the surface
// routes even when the new coastline approaches one of the map edges.
func (w *World) reserveSurfaceSlots() {
	for _, slot := range w.Slots() {
		if slot.Size == 0 {
			continue
		}
		for y := slot.Y - 3; y < slot.Y+slot.Size+3; y++ {
			for x := slot.X - 3; x < slot.X+slot.Size+3; x++ {
				w.set(x, y, Water)
			}
		}
	}
}

// placeTowns finds a dry spot near each zone's centre. The capital sits at the
// map centre and is the spawn point.
func (w *World) placeTowns() {
	n := float64(w.Size)
	for zi, z := range w.pack.Zones {
		tx, ty := z.CX*n, z.CY*n
		if z.Town.Style == "capital" {
			tx, ty = n/2, n/2
		} else {
			bestScore := -1.0
			for r := 0.0; r < 40 && bestScore < 0.97; r += 2 {
				for a := 0.0; a < 2*math.Pi; a += 0.35 {
					x, y := z.CX*n+math.Cos(a)*r, z.CY*n+math.Sin(a)*r
					score := w.landScore(int(x), int(y), int(z.Town.Radius)+3)
					if score > bestScore {
						bestScore, tx, ty = score, x, y
					}
				}
			}
		}
		w.Towns = append(w.Towns, TownInfo{
			Name: z.Town.Name, Zone: zi, X: math.Floor(tx) + .5, Y: math.Floor(ty) + .5, R: z.Town.Radius,
			Style: z.Town.Style, Faction: z.Town.Faction,
		})
	}
	w.SpawnX, w.SpawnY = w.Towns[0].X, w.Towns[0].Y
	for _, t := range w.Towns {
		if t.Style == "capital" {
			w.SpawnX, w.SpawnY = t.X+20, t.Y+3 // old town square, south of the statue
		}
	}
}

func (w *World) landScore(cx, cy, r int) float64 {
	land, total := 0, 0
	for y := cy - r; y <= cy+r; y += 2 {
		for x := cx - r; x <= cx+r; x += 2 {
			total++
			if w.InBounds(x, y) && w.Terrain[w.Index(x, y)] != Water && w.Terrain[w.Index(x, y)] != Lava {
				land++
			}
		}
	}
	return float64(land) / float64(max(total, 1))
}

// TownAt returns the town whose safe area contains (x, y).
func (w *World) TownAt(x, y float64) (int, bool) {
	for i, t := range w.Towns {
		if math.Hypot(x-t.X, y-t.Y) < t.R+2 {
			return i, true
		}
	}
	return -1, false
}

func (w *World) road(ax, ay, bx, by float64, width int) {
	steps := int(math.Hypot(bx-ax, by-ay) * 2)
	nx, ny := -(by - ay), bx-ax
	l := math.Hypot(nx, ny)
	nx, ny = nx/l, ny/l
	for s := 0; s <= steps; s++ {
		t := float64(s) / float64(steps)
		wob := math.Sin(t*math.Pi) * 10 * math.Sin(t*7+ax*0.1)
		x := ax + (bx-ax)*t + nx*wob
		y := ay + (by-ay)*t + ny*wob
		for oy := 0; oy < width; oy++ {
			for ox := 0; ox < width; ox++ {
				xi, yi := int(x)+ox, int(y)+oy
				if !w.InBounds(xi, yi) {
					continue
				}
				i := w.Index(xi, yi)
				switch w.Terrain[i] {
				case Water:
					w.Terrain[i] = Bridge
				case Lava:
					w.Terrain[i] = Ash
				case Bridge, Cobble, Building, CityWall:
				default:
					w.Terrain[i] = Road
				}
			}
		}
	}
}

func (w *World) scatterNodes() {
	n := w.Size
	for y := 1; y < n-1; y++ {
		for x := 1; x < n-1; x++ {
			idx := y*n + x
			t := w.Terrain[idx]
			if t == Road || !gatherable(t) {
				continue
			}
			if _, inTown := w.TownAt(float64(x)+.5, float64(y)+.5); inTown || w.Underground(float64(x), float64(y)) || w.nearPortal(x, y) {
				continue
			}
			if _, atPOI := w.POIAt(float64(x)+.5, float64(y)+.5, 8); atPOI {
				continue
			}
			c := float64(n) / 2
			dist := math.Hypot(float64(x)-c, float64(y)-c) / c
			zone := w.pack.Zones[w.Zone[idx]].ID
		resources:
			for ri, r := range w.pack.Resources {
				if dist < r.MinDistance {
					continue
				}
				if len(r.Zones) > 0 && !contains(r.Zones, zone) {
					continue
				}
				roll := Hash(int32(x), int32(y), w.seed^uint32(0x51ED+ri*7919))
				for _, rule := range r.Spawn {
					if terrainNames[rule.Terrain] == t && roll < rule.Chance {
						w.Nodes[idx] = uint8(ri + 1)
						w.Charges[idx] = r.Charges
						break resources
					}
				}
			}
		}
	}
}

func (w *World) nearPortal(x, y int) bool {
	for _, p := range w.Portals {
		if math.Abs(float64(x)-p.X) < 4 && math.Abs(float64(y)-p.Y) < 4 {
			return true
		}
	}
	return false
}

func contains(list []string, s string) bool {
	for _, v := range list {
		if v == s {
			return true
		}
	}
	return false
}

func (w *World) Index(x, y int) int { return y*w.Size + x }

func (w *World) InBounds(x, y int) bool { return x >= 0 && y >= 0 && x < w.Size && y < w.Size }

// Solid reports terrain that blocks both movement and line of sight.
func Solid(t Terrain) bool { return t == Wall || t == Building || t == CityWall }

// Blocked reports whether a tile cannot be walked on.
func (w *World) Blocked(x, y int) bool {
	if !w.InBounds(x, y) {
		return true
	}
	i := w.Index(x, y)
	t := w.Terrain[i]
	return t == Water || t == Lava || Solid(t) || (w.Nodes[i] != 0 && w.Charges[i] > 0)
}

// Free reports whether a circle of radius 0.3 at (x, y) fits on walkable tiles.
func (w *World) Free(x, y float64) bool {
	const r = 0.3
	for _, o := range [4][2]float64{{-r, -r}, {r, -r}, {-r, r}, {r, r}} {
		if w.Blocked(int(math.Floor(x+o[0])), int(math.Floor(y+o[1]))) {
			return false
		}
	}
	return true
}

// Step moves with axis-separated collision so entities slide along walls.
func (w *World) Step(x, y, dx, dy float64) (float64, float64) {
	if w.Free(x+dx, y) {
		x += dx
	}
	if w.Free(x, y+dy) {
		y += dy
	}
	return x, y
}

// ZoneOf returns the zone index for a position.
func (w *World) ZoneOf(x, y float64) int {
	xi, yi := int(x), int(y)
	if !w.InBounds(xi, yi) {
		return 0
	}
	return int(w.Zone[w.Index(xi, yi)])
}

// NearestNode finds the closest alive resource node within radius of (x, y).
func (w *World) NearestNode(x, y, radius float64) (int, bool) {
	best, bestD := -1, radius
	r := int(math.Ceil(radius))
	for ty := int(y) - r; ty <= int(y)+r; ty++ {
		for tx := int(x) - r; tx <= int(x)+r; tx++ {
			if !w.InBounds(tx, ty) {
				continue
			}
			i := w.Index(tx, ty)
			if w.Nodes[i] == 0 || w.Charges[i] <= 0 {
				continue
			}
			if d := math.Hypot(float64(tx)+0.5-x, float64(ty)+0.5-y); d <= bestD {
				best, bestD = i, d
			}
		}
	}
	return best, best >= 0
}

func encode[T ~uint8](cells []T) string {
	var b strings.Builder
	b.Grow(len(cells))
	for _, c := range cells {
		b.WriteByte('0' + byte(c))
	}
	return b.String()
}

func (w *World) EncodeTerrain() string { return encode(w.Terrain) }
func (w *World) EncodeNodes() string   { return encode(w.Nodes) }
func (w *World) EncodeZones() string   { return encode(w.Zone) }

// EncodeRect encodes the terrain of a rectangle row by row.
func (w *World) EncodeRect(x0, y0, size int) string {
	cells := make([]Terrain, 0, size*size)
	for y := y0; y < y0+size; y++ {
		cells = append(cells, w.Terrain[w.Index(x0, y):w.Index(x0, y)+size]...)
	}
	return encode(cells)
}

// Depleted lists node tiles that are currently used up.
func (w *World) Depleted() []int {
	out := []int{}
	for i, k := range w.Nodes {
		if k != 0 && w.Charges[i] <= 0 {
			out = append(out, i)
		}
	}
	return out
}

// landform is a low skyline. A metre of height is a full tile, and the
// isometric camera shows that rise almost unforeshortened, so the old
// tens-of-metres ridges folded the ground and cut sprites in half.
func landform(x, y float64, biome string, seed uint32) float64 {
	n := FBM(x/38, y/38, seed+812)
	crest := ridged(x/27, y/27, seed+77)
	switch biome {
	case "snow":
		return crest*6 + n*1.1
	case "forest":
		fold := math.Abs(math.Sin(x/16 + (n-0.5)*5.5 + math.Sin(y/23)))
		return fold*2.4 + crest*1.1
	case "desert":
		wind := x*0.35 + y*0.94
		dune := math.Pow(math.Abs(math.Sin(wind/7+(n-0.5)*2.4)), 1.35)
		mesa := smoothstep((crest - 0.7) / 0.14)
		return dune*1.8 + mesa*2.2
	case "ash":
		step := math.Floor(n*5) / 5
		trench := math.Exp(-math.Pow(math.Sin(x/29+y/18), 2) / 0.04)
		return math.Max(0, step*3.2+crest*0.5-trench*1.6)
	case "swamp":
		return n * 0.35
	case "coast":
		cliff := smoothstep((crest - 0.55) / 0.2)
		return n*0.7 + cliff*2.6
	case "taiga":
		fold := math.Abs(math.Sin(x/18 + (n-0.5)*4.2 + math.Sin(y/21)))
		return fold*1.8 + crest*1.4 + n*0.5
	case "highland":
		return crest*3.4 + n*1.2
	case "savanna":
		return n*0.9 + crest*0.45
	case "badlands":
		mesa := smoothstep((crest - 0.58) / 0.16)
		gully := math.Exp(-math.Pow(math.Sin(x/17+y/23), 2) / 0.05)
		return math.Max(0.15, n*1.1+mesa*3.4-gully*1.3)
	default:
		return n*1.4 + crest*0.7
	}
}

func (w *World) generateHeights(seed uint32) {
	w.Heights = make([]float64, (w.Size+1)*(w.Size+1))
	var castle *Structure
	for i := range w.Structures {
		if w.Structures[i].Kind == "castle_hill" {
			castle = &w.Structures[i]
		}
	}
	for y := 0; y <= w.Size; y++ {
		for x := 0; x <= w.Size; x++ {
			h := 0.0
			wet := false
			for dy := -1; dy <= 0; dy++ {
				for dx := -1; dx <= 0; dx++ {
					if !w.InBounds(x+dx, y+dy) {
						wet = true
						continue
					}
					switch w.Terrain[w.Index(x+dx, y+dy)] {
					case Water, Bridge:
						wet = true
					}
				}
			}
			if !wet {
				biome := w.pack.Zones[w.Zone[w.Index(min(x, w.Size-1), min(y, w.Size-1))]].Biome
				h = landform(float64(x), float64(y), biome, seed)
				for _, t := range w.Towns {
					d := math.Hypot(float64(x)-t.X, float64(y)-t.Y)
					h *= smoothstep((d - t.R - 2) / 14)
				}
				if castle != nil {
					cx, cy := float64(castle.X)+float64(castle.W)/2, float64(castle.Y)+float64(castle.H)/2
					d := math.Hypot(float64(x)-cx, float64(y)-cy)
					h = math.Max(h, 1.8*(1-smoothstep((d-float64(castle.W)/2)/7)))
				}
			}
			if w.Underground(float64(x), float64(y)) {
				h = -10
			}
			w.Heights[y*(w.Size+1)+x] = math.Round(h*100) / 100
		}
	}
}

// ClearLine prevents melee and interactions through walls and buildings.
func (w *World) ClearLine(ax, ay, bx, by float64) bool {
	steps := int(math.Ceil(math.Hypot(bx-ax, by-ay) * 8))
	for i := 1; i < steps; i++ {
		t := float64(i) / float64(steps)
		x, y := int(math.Floor(ax+(bx-ax)*t)), int(math.Floor(ay+(by-ay)*t))
		if !w.InBounds(x, y) || Solid(w.Terrain[w.Index(x, y)]) {
			return false
		}
	}
	return true
}
