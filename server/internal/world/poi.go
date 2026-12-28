package world

import (
	"math"
	"math/rand/v2"
	"slices"

	"github.com/villetacore/wildforge/server/internal/content"
)

// POI is a point of interest in the wilds: a farmstead, a camp, ruins, a
// shrine, a cave mouth or a rift. Some hold the entrance to an extra
// dungeon or another dimension.
type POI struct {
	Index    int     `json:"index"`
	Kind     string  `json:"kind"`
	Name     string  `json:"name"`
	Zone     int     `json:"zone"`
	X        float64 `json:"x"`
	Y        float64 `json:"y"`
	Dungeon  int     `json:"dungeon"`  // index into Dungeons, -1 = none
	Waystone int     `json:"waystone"` // index into Waystones, -1 = none
	PX       float64 `json:"-"`        // portal tile (dungeon entrance)
	PY       float64 `json:"-"`
}

// Waystone is a fast-travel stone. Players attune to one by walking near it.
type Waystone struct {
	Name string  `json:"name"`
	Zone int     `json:"zone"`
	X    float64 `json:"x"`
	Y    float64 `json:"y"`
}

// Slot is the square of the map reserved for one instanced area.
type Slot struct{ X, Y, Size int }

const DimensionSize = 84

// Slots returns the map square reserved for each dungeon definition (zone
// dungeons, extra caves, dimensions), or Size 0 when the map has no room.
// The squares sit in the ocean along the edges, out of sight of the coast.
func (w *World) Slots() []Slot {
	n, s := w.Size, DungeonSize
	zone := [][2]int{
		{2, 2}, {n - s - 2, 2}, {2, n - s - 2}, {n - s - 2, n - s - 2},
		{n/2 - s/2 - 60, 2}, {n/2 - s/2 + 60, n - s - 2},
		{150, n - s - 2}, {210, n - s - 2}, {350, n - s - 2},
		{2, 300}, {2, 370},
	}
	caves := [][2]int{{62, 2}, {n/2 - 24, 2}, {n/2 + 44, 2}, {n - 132, 2}}
	dims := [][2]int{{62, n - DimensionSize - 2}, {n - DimensionSize - 2, n / 6}}
	var zi, ci, di int
	out := make([]Slot, len(w.pack.Dungeons))
	for i, d := range w.pack.Dungeons {
		switch {
		case w.Size < 2*DungeonSize+8:
		case d.Kind == "dungeon" && zi < len(zone):
			out[i] = Slot{zone[zi][0], zone[zi][1], s}
			zi++
		case d.Kind == "cave" && ci < len(caves) && n >= 400:
			out[i] = Slot{caves[ci][0], caves[ci][1], s}
			ci++
		case d.Kind == "dimension" && di < len(dims) && n >= 400:
			out[i] = Slot{dims[di][0], dims[di][1], DimensionSize}
			di++
		}
	}
	return out
}

func (w *World) inSlot(x, y, margin int) bool {
	for _, s := range w.Slots() {
		if s.Size > 0 && x >= s.X-margin && y >= s.Y-margin && x < s.X+s.Size+margin && y < s.Y+s.Size+margin {
			return true
		}
	}
	return false
}

func biomeGround(biome string) Terrain {
	switch biome {
	case "snow":
		return Snow
	case "ash":
		return Ash
	case "swamp":
		return Swamp
	case "desert":
		return Sand
	case "coast":
		return Pebble
	case "taiga":
		return Taiga
	case "highland":
		return Heather
	case "savanna":
		return Steppe
	case "badlands":
		return Clay
	}
	return Grass
}

// placePOIs scatters points of interest through every zone: the kinds a zone
// must have (story locations, dungeon and rift entrances) first, then a
// weighted mix that suits the biome.
func (w *World) placePOIs() {
	pk := w.pack.POIs
	r := rand.New(rand.NewPCG(uint64(w.seed), 0x9015))
	roadDist := w.roadDistances()
	for zi, z := range w.pack.Zones {
		var want []string
		var dungeons []int
		for _, k := range pk.Kinds {
			if slices.Contains(k.Always, z.ID) {
				want = append(want, k.ID)
				dungeons = append(dungeons, -1)
			}
		}
		slots := w.Slots()
		for di, d := range w.pack.Dungeons {
			if d.POI != "" && d.ZoneIdx == zi && slots[di].Size > 0 {
				want = append(want, d.POI)
				dungeons = append(dungeons, di)
			}
		}
		var pool []*content.POIKind
		for i := range pk.Kinds {
			k := &pk.Kinds[i]
			if k.Weight > 0 && slices.Contains(k.Biomes, z.Biome) {
				pool = append(pool, k)
			}
		}
		count := map[string]int{}
		for _, k := range want {
			count[k]++
		}
		for tries := 0; len(want) < pk.PerZone && tries < 60 && len(pool) > 0; tries++ {
			k := weightedKind(pool, r)
			if count[k.ID] >= 2 {
				continue
			}
			count[k.ID]++
			want = append(want, k.ID)
			dungeons = append(dungeons, -1)
		}
		for i, kind := range want {
			x, y, ok := w.findPOISpot(zi, kind, roadDist, r)
			if !ok {
				continue
			}
			w.stampPOI(w.pack.POIKind(kind), zi, x, y, dungeons[i], r)
			switch kind {
			case "farm", "nomads", "lodge", "shrine", "mine":
				w.joinRoad(x, y, roadDist[w.Index(x, y)])
			}
		}
		for extra := 0; extra < 10; extra++ {
			have := 0
			for _, p := range w.POIs {
				if p.Zone == zi {
					have++
				}
			}
			if have >= 5 {
				break
			}
			x, y, ok := w.findPOISpot(zi, "ruins", roadDist, r)
			if !ok {
				break
			}
			w.stampPOI(w.pack.POIKind("ruins"), zi, x, y, -1, r)
		}
	}
}

func weightedKind(pool []*content.POIKind, r *rand.Rand) *content.POIKind {
	total := 0.0
	for _, k := range pool {
		total += k.Weight
	}
	v := r.Float64() * total
	for _, k := range pool {
		if v -= k.Weight; v < 0 {
			return k
		}
	}
	return pool[len(pool)-1]
}

func (w *World) findPOISpot(zi int, kind string, roadDist []int, r *rand.Rand) (int, int, bool) {
	t := w.Towns[zi]
	best, bestX, bestY := math.Inf(1), 0, 0
	desired := 24
	switch kind {
	case "farm", "nomads":
		desired = 9
	case "shrine", "bandit_camp":
		desired = 14
	case "lodge", "mine":
		desired = 21
	case "cave", "cult_camp", "hermit", "rift":
		desired = 40
	}
	consider := func(x, y int) {
		if x < 12 || y < 12 || x >= w.Size-12 || y >= w.Size-12 || int(w.Zone[w.Index(x, y)]) != zi {
			return
		}
		if w.inSlot(x, y, 10) || w.landScore(x, y, 6) < 0.85 {
			return
		}
		for _, o := range w.Towns {
			if math.Hypot(float64(x)-o.X, float64(y)-o.Y) < o.R+12 {
				return
			}
		}
		for _, p := range w.POIs {
			if math.Hypot(float64(x)-p.X, float64(y)-p.Y) < 18 {
				return
			}
		}
		for oy := -6; oy <= 6; oy++ {
			for ox := -6; ox <= 6; ox++ {
				if c := w.at(x+ox, y+oy); c == Building || c == Portal || c == Bridge || c == CityWall {
					return
				}
			}
		}
		road := roadDist[w.Index(x, y)]
		score := float64(abs(road-desired)) + r.Float64()*12
		if kind == "farm" {
			score += math.Abs(math.Abs(float64(x)-w.RiverX(y))-16) * .16
		}
		if kind == "lodge" && (w.at(x, y) == Forest || w.at(x, y) == Taiga) {
			score *= .68
		}
		if score < best {
			best, bestX, bestY = score, x, y
		}
	}
	for try, viable := 0, 0; try < 1400 && viable < 28; try++ {
		a := r.Float64() * 2 * math.Pi
		d := t.R + 14 + r.Float64()*150
		x, y := int(t.X+math.Cos(a)*d), int(t.Y+math.Sin(a)*d)
		before := best
		consider(x, y)
		if best < before {
			viable++
		}
	}
	if math.IsInf(best, 1) {
		for y := 12; y < w.Size-12; y += 4 {
			for x := 12; x < w.Size-12; x += 4 {
				consider(x, y)
			}
		}
	}
	return bestX, bestY, !math.IsInf(best, 1)
}

type piece struct {
	dx, dy, w, h int
	kind         string
	solid        bool
	door         int
}

var poiLayouts = map[string][]piece{
	"farm":        {{-4, -3, 4, 3, "house", true, 2}, {2, -4, 3, 3, "mill", true, 2}, {-5, 1, 5, 4, "field", false, 0}},
	"lodge":       {{-2, -3, 3, 3, "hut", true, 2}, {2, -2, 1, 2, "rack", true, 0}, {0, 2, 1, 1, "campfire", false, 0}},
	"bandit_camp": {{-4, -4, 2, 2, "tent", true, 2}, {2, -4, 2, 2, "tent", true, 2}, {-4, 2, 2, 2, "tent", true, 0}, {2, 2, 2, 2, "tent", true, 0}, {0, 0, 1, 1, "campfire", false, 0}},
	"cult_camp":   {{-1, -1, 2, 2, "altar", true, 2}, {-5, -4, 2, 2, "tent", true, 2}, {3, -4, 2, 2, "tent", true, 2}, {-3, 2, 1, 1, "brazier", true, 0}, {3, 2, 1, 1, "brazier", true, 0}},
	"ruins":       {{-4, -4, 6, 1, "ruin", true, 0}, {-4, -3, 1, 4, "ruin", true, 0}, {3, 0, 1, 4, "ruin", true, 0}, {0, 4, 3, 1, "ruin", true, 0}, {3, -3, 1, 1, "pillar", true, 0}},
	"shrine":      {{-1, -1, 2, 2, "shrine", true, 2}},
	"witch_hut":   {{-2, -3, 3, 3, "hut", true, 2}, {2, 1, 1, 1, "cauldron", true, 0}},
	"nomads":      {{-4, -3, 2, 2, "tent", true, 1}, {2, -3, 2, 2, "tent", true, 3}, {-1, 3, 2, 2, "tent", true, 0}, {0, 0, 1, 1, "campfire", false, 0}},
	"hermit":      {{-2, -3, 3, 3, "hut", true, 2}},
	"mine":        {{-2, -3, 4, 2, "mine", true, 2}},
	"cave":        {{-2, -3, 4, 2, "cave", true, 2}},
	"rift":        {{-1, 0, 3, 1, "rift", false, 2}},
}

// npcSpots are where a kind's NPCs stand, relative to its centre.
var poiNPCs = map[string][][2]float64{
	"farm": {{-2, 0.8}}, "lodge": {{-1.5, 2}}, "shrine": {{0, 1.8}, {2.2, 2.2}}, "witch_hut": {{0.5, 1.8}},
	"nomads": {{1.6, 1.6}}, "hermit": {{-0.5, 1.6}}, "mine": {{2.6, 0.5}}, "cave": {{2.6, 0.5}}, "rift": {{2.8, 1.8}},
}

func (w *World) stampPOI(k *content.POIKind, zi, cx, cy, dungeon int, r *rand.Rand) {
	z := w.pack.Zones[zi]
	ground := biomeGround(z.Biome)
	for y := cy - 6; y <= cy+6; y++ {
		for x := cx - 6; x <= cx+6; x++ {
			if math.Hypot(float64(x-cx), float64(y-cy)) > 6.3 {
				continue
			}
			switch w.at(x, y) {
			case Water, Road, Bridge, Building, Portal, Lava:
			default:
				w.set(x, y, ground)
			}
		}
	}
	used := map[string]bool{}
	for _, p := range w.POIs {
		used[p.Name] = true
	}
	name := k.Names[r.IntN(len(k.Names))]
	for off := range k.Names {
		if n := k.Names[(slices.Index(k.Names, name)+off)%len(k.Names)]; !used[n] {
			name = n
			break
		}
	}
	p := POI{Index: len(w.POIs), Kind: k.ID, Name: name, Zone: zi, X: float64(cx) + .5, Y: float64(cy) + .5, Dungeon: dungeon, Waystone: -1}
	style := w.Towns[zi].Style
	st := townStyles[style]
	if k.ID == "witch_hut" {
		style = "stilts"
	}
	for _, pc := range poiLayouts[k.ID] {
		x, y := cx+pc.dx, cy+pc.dy
		s := Structure{X: x, Y: y, W: pc.w, H: pc.h, Kind: pc.kind, Style: style, Solid: pc.solid, Door: pc.door, Floors: 1,
			Wall: pick(st.walls, x, y, 5), Roof: pick(st.roofs, x, y, 6)}
		if pc.kind == "house" || pc.kind == "hut" || pc.kind == "shrine" || pc.kind == "mine" || pc.kind == "cave" {
			s.Name = name
		}
		w.addStructure(s, func(int, int) bool { return true })
	}
	if k.Chest {
		w.set(cx, cy, Chest)
	}
	if dungeon >= 0 {
		px, py := cx, cy
		if k.ID == "mine" || k.ID == "cave" {
			py = cy - 1
		}
		w.set(px, py, Portal)
		p.PX, p.PY = float64(px)+.5, float64(py)+.5
	}
	site := len(w.POIs) + 1
	spots := poiNPCs[k.ID]
	for i, role := range k.NPCs {
		off := [2]float64{float64(i)*1.5 - 1, 2}
		if i < len(spots) {
			off = spots[i]
		}
		w.NPCSpots = append(w.NPCSpots, NPCSpot{Role: role, X: float64(cx) + .5 + off[0], Y: float64(cy) + .5 + off[1], Town: zi, Site: site})
	}
	w.POIs = append(w.POIs, p)
	if k.Waystone {
		w.POIs[len(w.POIs)-1].Waystone = w.placeWaystone(name, zi, float64(cx)+.5, float64(cy)+.5, 4, 7, site)
	}
}

// placeWaystone puts a standing stone on a free tile between rMin and rMax
// of (x, y), with room in front for the stone's NPC spot.
func (w *World) placeWaystone(name string, zone int, x, y, rMin, rMax float64, site int) int {
	free := func(tx, ty int) bool {
		c := w.at(tx, ty)
		return w.InBounds(tx, ty) && !Solid(c) && c != Water && c != Lava && c != Bridge && c != Portal && c != Chest
	}
	for rr := rMin; rr <= rMax; rr += 0.5 {
		for a := 0.0; a < 2*math.Pi; a += math.Pi / 10 {
			tx, ty := int(math.Floor(x+math.Cos(a)*rr)), int(math.Floor(y+math.Sin(a)*rr))
			if !free(tx, ty) || !free(tx, ty+1) || !free(tx, ty+2) || w.spotNear(float64(tx)+.5, float64(ty)+1.6, 3.2) {
				continue
			}
			idx := len(w.Waystones)
			w.addStructure(Structure{X: tx, Y: ty, W: 1, H: 1, Kind: "waystone", Style: w.Towns[zone].Style, Solid: true, Name: name}, func(int, int) bool { return true })
			w.Waystones = append(w.Waystones, Waystone{Name: name, Zone: zone, X: float64(tx) + .5, Y: float64(ty) + 1.6})
			w.NPCSpots = append(w.NPCSpots, NPCSpot{Role: "waystone", X: float64(tx) + .5, Y: float64(ty) + 1.6, Town: zone, Name: name, Tier: idx, Site: site})
			return idx
		}
	}
	return -1
}

// spotNear keeps a waystone from crowding another NPC: interacting picks
// the nearest one, so the stone needs room of its own.
func (w *World) spotNear(x, y, r float64) bool {
	for _, s := range w.NPCSpots {
		if math.Hypot(s.X-x, s.Y-y) < r {
			return true
		}
	}
	return false
}

// placeTownWaystones gives every town a waystone near its centre (the
// capital's stands on the Old Town square).
func (w *World) placeTownWaystones() {
	for i, t := range w.Towns {
		x, y, rMin := t.X, t.Y, 3.0
		if t.Style == "capital" {
			x, y, rMin = w.SpawnX, w.SpawnY, 3.5
		}
		w.placeWaystone(t.Name, i, x, y, rMin, 9, 0)
	}
}

// placeRoadNPCs posts road wardens, peddlers and pilgrims along the roads
// between towns.
func (w *World) placeRoadNPCs() {
	type cand struct {
		x, y int
		h    float64
	}
	var cands []cand
	for y := 4; y < w.Size-4; y++ {
		for x := 4; x < w.Size-4; x++ {
			if w.at(x, y) != Road || w.inSlot(x, y, 4) {
				continue
			}
			far := true
			for _, t := range w.Towns {
				if math.Hypot(float64(x)-t.X, float64(y)-t.Y) < t.R+16 {
					far = false
				}
			}
			if far {
				cands = append(cands, cand{x, y, Hash(int32(x), int32(y), w.seed+77)})
			}
		}
	}
	slices.SortFunc(cands, func(a, b cand) int {
		if a.h < b.h {
			return -1
		}
		if a.h > b.h {
			return 1
		}
		return 0
	})
	roles := []string{"warden", "peddler", "pilgrim"}
	var placed [][2]int
	for _, c := range cands {
		if len(placed) >= 15 {
			break
		}
		ok := true
		for _, p := range placed {
			if math.Hypot(float64(c.x-p[0]), float64(c.y-p[1])) < 40 {
				ok = false
			}
		}
		if !ok {
			continue
		}
		role := roles[len(placed)%len(roles)]
		w.spot(role, float64(c.x)+1.6, float64(c.y)+.5, int(w.Zone[w.Index(c.x, c.y)]))
		placed = append(placed, [2]int{c.x, c.y})
	}
}

// POIAt returns the point of interest within r of (x, y).
func (w *World) POIAt(x, y, r float64) (*POI, bool) {
	for i := range w.POIs {
		if math.Hypot(w.POIs[i].X-x, w.POIs[i].Y-y) < r {
			return &w.POIs[i], true
		}
	}
	return nil, false
}
