package game

import (
	"fmt"
	"math"
	"math/rand/v2"

	"github.com/villetacore/wildforge/server/internal/content"
	"github.com/villetacore/wildforge/server/internal/protocol"
	"github.com/villetacore/wildforge/server/internal/world"
)

// ---- camps: bandit, cult and undead camps at points of interest

type camp struct {
	poi     int
	alive   map[int64]bool
	respawn float64
}

const campRespawn = 300.0

func (g *Game) spawnCamps() {
	for _, poi := range g.world.POIs {
		if k := g.pack.POIKind(poi.Kind); k != nil && k.Camp != nil {
			c := &camp{poi: poi.Index, alive: map[int64]bool{}}
			g.camps = append(g.camps, c)
			g.fillCamp(len(g.camps)-1, k.Camp)
		}
	}
}

func (g *Game) poiLevel(poi world.POI) int {
	z := g.pack.Zones[poi.Zone]
	return z.MinLevel + (z.MaxLevel-z.MinLevel)*3/5
}

func (g *Game) fillCamp(ci int, def *content.POICamp) {
	c := g.camps[ci]
	poi := g.world.POIs[c.poi]
	z := g.pack.Zones[poi.Zone]
	level := g.poiLevel(poi)
	for i := 0; i < def.Count; i++ {
		a := float64(i)/float64(def.Count)*2*math.Pi + rand.Float64()*0.4
		x, y := poi.X+math.Cos(a)*2.6, poi.Y+math.Sin(a)*2.6
		if !g.world.Free(x, y) {
			x, y = poi.X+0.5, poi.Y+1.5
		}
		fam := g.pack.Family(def.Families[i%len(def.Families)])
		rank := g.rollRank()
		if i == 0 && def.Elite {
			rank = g.rankIndex("elite")
		}
		e := g.makeEnemy(fam, g.rollElement(fam, z.Elements), rank, level+rand.IntN(2), g.rollTraits(rank), x, y)
		if i == 0 && def.Elite {
			e.Name = map[string]string{"bandit": "Bandit Chief", "cultist": "Cult Zealot"}[fam.ID]
			if e.Name == "" {
				e.Name = "Warlord " + fam.Name
			}
			e.Loot *= 2
		}
		e.Zone, e.Camp = poi.Zone, ci+1
		id := g.newID()
		g.enemies[id] = e
		c.alive[id] = true
	}
}

func (g *Game) campKill(p *Player, id int64, e *Enemy) {
	c := g.camps[e.Camp-1]
	delete(c.alive, id)
	if len(c.alive) > 0 {
		return
	}
	c.respawn = campRespawn
	poi := g.world.POIs[c.poi]
	gold := 30 + g.poiLevel(poi)*8
	p.Ch.Gold += gold
	g.giveXP(p, 40+g.poiLevel(poi)*12)
	g.addFx("level", p.Ch.X, p.Ch.Y, "Camp cleared!")
	p.system(fmt.Sprintf("You cleared %s! +%d gold.", poi.Name, gold))
	if f := g.world.Towns[poi.Zone].Faction; f != "" {
		g.changeRep(p, f, 40)
	}
}

func (g *Game) tickCamps() {
	for ci, c := range g.camps {
		if len(c.alive) > 0 || c.respawn <= 0 {
			continue
		}
		if c.respawn -= dt; c.respawn > 0 {
			continue
		}
		poi := g.world.POIs[c.poi]
		near := false
		for _, p := range g.players {
			if dist(p.Ch.X, p.Ch.Y, poi.X, poi.Y) < 25 {
				near = true
			}
		}
		if near {
			c.respawn = 10 // never repopulate in front of a player
			continue
		}
		g.fillCamp(ci, g.pack.POIKind(poi.Kind).Camp)
	}
}

// ---- world events

type worldEvent struct {
	Kind, Name string
	X, Y, T    float64
	IDs        map[int64]bool
	Boss       int64
	spawnT     float64
}

func (g *Game) isNight() bool {
	t := g.TimeOfDay()
	return t < 0.22 || t > 0.8
}

func (g *Game) bloodMoon() bool { return g.event != nil && g.event.Kind == "bloodmoon" }

func (g *Game) tickEvents() {
	ev := g.event
	if ev == nil {
		if len(g.players) == 0 {
			return
		}
		if g.eventT -= dt; g.eventT <= 0 {
			g.eventT = randRange(240, 420)
			g.startEvent("")
		}
		return
	}
	ev.T -= dt
	if ev.Kind == "bloodmoon" {
		if ev.spawnT -= dt; ev.spawnT <= 0 {
			ev.spawnT = 4
			g.spawnEnemy()
		}
	}
	if ev.T <= 0 {
		g.endEvent(false)
	}
}

// startEvent begins a world event; kind "" picks one at random.
func (g *Game) startEvent(kind string) bool {
	if g.event != nil {
		return false
	}
	if kind == "" {
		pool := []string{"raid", "raid", "raid", "rift", "rift", "goblin", "goblin"}
		if g.isNight() {
			pool = append(pool, "bloodmoon", "bloodmoon")
		}
		kind = pool[rand.IntN(len(pool))]
	}
	ev := &worldEvent{Kind: kind, IDs: map[int64]bool{}, T: 300}
	add := func(e *Enemy) int64 {
		id := g.newID()
		e.Event = true
		g.enemies[id] = e
		ev.IDs[id] = true
		return id
	}
	switch kind {
	case "raid":
		ti := 1 + rand.IntN(len(g.world.Towns)-1)
		t := g.world.Towns[ti]
		x, y, ok := g.roadNear(t.X, t.Y, t.R+12, t.R+30)
		if !ok {
			return false
		}
		z := g.pack.Zones[ti]
		level := (z.MinLevel + z.MaxLevel) / 2
		fam := g.pack.Family("bandit")
		for i := 0; i < 6; i++ {
			rank := g.rollRank()
			if i == 0 {
				rank = g.rankIndex("champion")
			}
			e := g.makeEnemy(fam, g.rollElement(fam, z.Elements), rank, level, g.rollTraits(rank), x+randRange(-3, 3), y+randRange(-3, 3))
			e.Zone = ti
			if i == 0 {
				e.Name = "Raider Captain " + g.pack.Bestiary.BossNames[rand.IntN(len(g.pack.Bestiary.BossNames))]
				e.Loot *= 3
				ev.Boss = add(e)
			} else {
				add(e)
			}
		}
		ev.X, ev.Y, ev.Name = x, y, "Bandit raid near "+t.Name
		g.broadcastSystem(fmt.Sprintf("Bandits are raiding the road near %s! Drive them off for a bounty.", t.Name))
	case "rift":
		var rifts []world.POI
		for _, poi := range g.world.POIs {
			if poi.Kind == "rift" && poi.Dungeon >= 0 {
				rifts = append(rifts, poi)
			}
		}
		if len(rifts) == 0 {
			return false
		}
		poi := rifts[rand.IntN(len(rifts))]
		def := g.pack.Dungeons[poi.Dungeon]
		for i := 0; i < 7; i++ {
			a := rand.Float64() * 2 * math.Pi
			x, y := poi.X+math.Cos(a)*randRange(4, 8), poi.Y+math.Sin(a)*randRange(4, 8)
			if !g.world.Free(x, y) {
				continue
			}
			fam := g.pack.Family(def.Families[rand.IntN(len(def.Families))])
			rank := g.rollRank()
			if i == 0 {
				rank = g.rankIndex("champion")
			}
			e := g.makeEnemy(fam, g.rollElement(fam, def.Elements), rank, def.Level-3, g.rollTraits(rank), x, y)
			e.Zone = poi.Zone
			if i == 0 {
				e.Name = "Riftborn " + e.Name
				ev.Boss = add(e)
			} else {
				add(e)
			}
		}
		ev.X, ev.Y, ev.Name = poi.X, poi.Y, "Rift surge: "+def.Name
		g.broadcastSystem(fmt.Sprintf("A rift surge tears open near %s! Creatures of %s pour into our world.", g.world.Towns[poi.Zone].Name, def.Name))
	case "goblin":
		var cands []*Player
		for _, p := range g.players {
			if _, safe := g.world.TownAt(p.Ch.X, p.Ch.Y); !safe && !g.world.Underground(p.Ch.X, p.Ch.Y) {
				cands = append(cands, p)
			}
		}
		if len(cands) == 0 {
			return false
		}
		p := cands[rand.IntN(len(cands))]
		var x, y float64
		found := false
		for range 40 {
			a := rand.Float64() * 2 * math.Pi
			x, y = p.Ch.X+math.Cos(a)*10, p.Ch.Y+math.Sin(a)*10
			if _, safe := g.world.TownAt(x, y); g.world.Free(x, y) && !safe && !g.world.Underground(x, y) {
				found = true
				break
			}
		}
		if !found {
			return false
		}
		fam := g.pack.Family("imp")
		rank := g.rankIndex("veteran")
		e := g.makeEnemy(fam, g.pack.Element("none"), rank, p.Ch.Level, nil, x, y)
		e.Name, e.Flee = "Treasure Imp", true
		e.MaxHP *= 3
		e.HP = e.MaxHP
		e.Speed *= 1.25
		e.GoldMult *= 12
		e.Loot *= 6
		e.Color, e.Glow = "#ffd040", "#ffd040"
		e.Zone = g.world.ZoneOf(x, y)
		ev.Boss = add(e)
		ev.T, ev.X, ev.Y, ev.Name = 75, x, y, "Treasure Imp"
		g.broadcastSystem(fmt.Sprintf("A Treasure Imp laden with gold was spotted in %s! Catch it before it vanishes.", g.pack.Zones[e.Zone].Name))
	case "bloodmoon":
		ev.T, ev.Name = 180, "Blood Moon"
		g.broadcastSystem("The Blood Moon rises! Monsters swarm the wilds, but every kill is worth more.")
	default:
		return false
	}
	g.event = ev
	return true
}

// roadNear picks a random road tile in the ring between rMin and rMax.
func (g *Game) roadNear(x, y, rMin, rMax float64) (float64, float64, bool) {
	var cands [][2]float64
	for ty := int(y - rMax); ty <= int(y+rMax); ty++ {
		for tx := int(x - rMax); tx <= int(x+rMax); tx++ {
			cx, cy := float64(tx)+.5, float64(ty)+.5
			if d := dist(x, y, cx, cy); d < rMin || d > rMax || !g.world.InBounds(tx, ty) {
				continue
			}
			if g.world.Terrain[g.world.Index(tx, ty)] == world.Road && g.world.Free(cx, cy) {
				cands = append(cands, [2]float64{cx, cy})
			}
		}
	}
	if len(cands) == 0 {
		return 0, 0, false
	}
	c := cands[rand.IntN(len(cands))]
	return c[0], c[1], true
}

func (g *Game) endEvent(success bool) {
	ev := g.event
	g.event = nil
	for id := range ev.IDs {
		delete(g.enemies, id)
	}
	switch {
	case success:
	case ev.Kind == "goblin":
		g.broadcastSystem("The Treasure Imp escaped with its gold.")
	case ev.Kind == "bloodmoon":
		g.broadcastSystem("The Blood Moon sets.")
	default:
		g.broadcastSystem(ev.Name + " is over.")
	}
}

func (g *Game) eventKill(p *Player, id int64) {
	ev := g.event
	if ev == nil || !ev.IDs[id] {
		return
	}
	delete(ev.IDs, id)
	if id == ev.Boss {
		ev.Boss = 0
		switch ev.Kind {
		case "goblin":
			g.broadcastSystem(fmt.Sprintf("%s caught the Treasure Imp!", p.Name))
		default:
			gold := 80 + p.Ch.Level*12
			p.Ch.Gold += gold
			g.giveXP(p, 100+p.Ch.Level*20)
			g.addFx("gold", p.Ch.X, p.Ch.Y, fmt.Sprintf("+%dg", gold))
			p.system(fmt.Sprintf("Bounty: +%d gold for slaying the leader.", gold))
		}
	}
	if len(ev.IDs) == 0 {
		g.broadcastSystem(fmt.Sprintf("%s — the threat is over. Well fought, %s!", ev.Name, p.Name))
		g.endEvent(true)
	}
}

func (g *Game) eventViews() []protocol.EventView {
	ev := g.event
	if ev == nil {
		return []protocol.EventView{}
	}
	x, y := ev.X, ev.Y
	if e, ok := g.enemies[ev.Boss]; ok {
		x, y = e.X, e.Y
	}
	return []protocol.EventView{{Kind: ev.Kind, Name: ev.Name, X: math.Round(x*10) / 10, Y: math.Round(y*10) / 10, T: math.Round(ev.T)}}
}

func (g *Game) eventMarks() []protocol.Mark {
	var out []protocol.Mark
	for _, v := range g.eventViews() {
		if v.Kind != "bloodmoon" {
			out = append(out, protocol.Mark{X: v.X, Y: v.Y, Label: v.Name, Color: "#ff5040"})
		}
	}
	return out
}

// fleeAI makes treasure imps run from the nearest player.
func (g *Game) fleeAI(e *Enemy, speed float64) {
	var nx, ny float64
	best := 14.0
	for _, p := range g.players {
		if d := dist(p.Ch.X, p.Ch.Y, e.X, e.Y); d < best && d > 0.01 {
			best, nx, ny = d, (e.X-p.Ch.X)/d, (e.Y-p.Ch.Y)/d
		}
	}
	if best == 14 {
		e.WanderT -= dt
		if e.WanderT <= 0 {
			e.WanderT = randRange(1, 3)
			a := rand.Float64() * 2 * math.Pi
			e.WX, e.WY = math.Cos(a), math.Sin(a)
		}
		nx, ny = e.WX*0.4, e.WY*0.4
	}
	if e.Anim != "walk" {
		e.anim("walk")
	}
	ox, oy := e.X, e.Y
	g.enemyStep(e, nx*speed*dt, ny*speed*dt)
	if e.X == ox && e.Y == oy {
		// Cornered: slide sideways.
		g.enemyStep(e, -ny*speed*dt, nx*speed*dt)
	}
}
