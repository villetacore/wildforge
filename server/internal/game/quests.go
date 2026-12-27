package game

import (
	"fmt"
	"math"
	"math/rand/v2"
	"slices"
	"strings"

	"github.com/villetacore/wildforge/server/internal/content"
	"github.com/villetacore/wildforge/server/internal/protocol"
)

// Quests: the story chain from quests.json plus one side quest per point of
// interest that has a quest-giving NPC. Steps are talk, kill, collect, slay
// (a named enemy spawned for the player), boss (a dungeon boss) and visit
// (enter a dungeon or dimension).

const maxQuests = 12

func plural(name string) string {
	switch {
	case strings.HasSuffix(name, "f"):
		return name[:len(name)-1] + "ves"
	case strings.HasSuffix(name, "s"):
		return name
	}
	return name + "s"
}

// buildSideQuests turns every point of interest's quest template into a
// concrete quest scaled to its zone.
func (g *Game) buildSideQuests() {
	g.sideQuests = map[string]*content.QuestDef{}
	for _, poi := range g.world.POIs {
		k := g.pack.POIKind(poi.Kind)
		if k == nil || k.Quest == nil || len(k.NPCs) == 0 {
			continue
		}
		t := k.Quest
		z := g.pack.Zones[poi.Zone]
		fam := t.Families[poi.Index%len(t.Families)]
		for off := range t.Families {
			f := t.Families[(poi.Index+off)%len(t.Families)]
			if slices.Contains(z.Families, f) {
				fam = f
				break
			}
		}
		famName := plural(g.pack.Family(fam).Name)
		level := (z.MinLevel + z.MaxLevel) / 2
		text := strings.NewReplacer("{count}", fmt.Sprint(t.Count), "{family}", famName).Replace(t.Text)
		step := content.QuestStep{Kind: t.Kind, Families: []string{fam}, Zone: z.ID, Count: t.Count, Item: t.Item, Chance: t.Chance}
		if t.Kind == "collect" {
			step.Text = fmt.Sprintf("Collect %d %s from %s", t.Count, g.pack.Item(t.Item).Name, famName)
		} else {
			step.Text = fmt.Sprintf("Kill %d %s in %s", t.Count, famName, z.Name)
		}
		role := g.pack.Role(k.NPCs[0])
		id := fmt.Sprintf("side:%d", poi.Index)
		g.sideQuests[id] = &content.QuestDef{
			ID: id, Title: t.Title, Level: max(1, z.MinLevel-1), Text: text,
			Giver:  content.QuestGiver{Role: role.ID, Zone: z.ID, Site: poi.Index + 1},
			Steps:  []content.QuestStep{step, {Kind: "talk", Role: role.ID, Zone: z.ID, Site: poi.Index + 1, Text: fmt.Sprintf("Return to the %s at %s", role.Title, poi.Name)}},
			Reward: content.QuestReward{Gold: t.Gold * (4 + level) / 4, XP: t.XP * (1 + level) / 2},
		}
	}
}

func (g *Game) questDef(id string) *content.QuestDef {
	if q := g.pack.Quest(id); q != nil {
		return q
	}
	return g.sideQuests[id]
}

func (g *Game) zoneIdx(id string) int {
	if i, ok := g.pack.ZoneIndex(id); ok {
		return i
	}
	return -1
}

func (g *Game) npcMatches(n *NPC, role, zone string, site int) bool {
	return n.Role.ID == role && (zone == "" || n.Town == g.zoneIdx(zone)) && (site == 0 || n.Site == site)
}

func (g *Game) findNPC(role, zone string, site int) *NPC {
	var best *NPC
	for _, n := range g.npcs {
		if g.npcMatches(n, role, zone, site) && (best == nil || n.ID < best.ID) {
			best = n
		}
	}
	return best
}

func (g *Game) questIndex(c *Character, id string) int {
	for i, q := range c.Quests {
		if q.ID == id {
			return i
		}
	}
	return -1
}

func (g *Game) questKey(q *QuestState) string { return fmt.Sprintf("%s#%d", q.ID, q.Step) }

// available lists the quests an NPC can give right now.
func (g *Game) questOffers(p *Player, n *NPC) []*content.QuestDef {
	c := p.Ch
	var out []*content.QuestDef
	consider := func(q *content.QuestDef) {
		if !g.npcMatches(n, q.Giver.Role, q.Giver.Zone, q.Giver.Site) || slices.Contains(c.DoneQuests, q.ID) || g.questIndex(c, q.ID) >= 0 {
			return
		}
		if q.Requires != "" && !slices.Contains(c.DoneQuests, q.Requires) {
			return
		}
		out = append(out, q)
	}
	for i := range g.pack.Quests.Story {
		consider(&g.pack.Quests.Story[i])
	}
	ids := make([]string, 0, len(g.sideQuests))
	for id := range g.sideQuests {
		ids = append(ids, id)
	}
	slices.Sort(ids)
	for _, id := range ids {
		consider(g.sideQuests[id])
	}
	return out
}

func (g *Game) rewardText(r content.QuestReward) string {
	// One reward per line so every line can be translated on its own.
	parts := []string{"Reward:"}
	if r.Gold > 0 {
		parts = append(parts, fmt.Sprintf("• %d gold", r.Gold))
	}
	if r.XP > 0 {
		parts = append(parts, fmt.Sprintf("• %d XP", r.XP))
	}
	ids := make([]string, 0, len(r.Items))
	for id := range r.Items {
		ids = append(ids, id)
	}
	slices.Sort(ids)
	for _, id := range ids {
		if it := g.pack.Item(id); it != nil {
			parts = append(parts, fmt.Sprintf("• %d× %s", r.Items[id], it.Name))
		}
	}
	if r.Gear > 0 {
		parts = append(parts, "• Gear: "+g.pack.Gear.Rarities[min(r.Gear, len(g.pack.Gear.Rarities)-1)].Name)
	}
	if r.Title != "" {
		parts = append(parts, "• Title: "+r.Title)
	}
	factions := make([]string, 0, len(r.Rep))
	for f := range r.Rep {
		factions = append(factions, f)
	}
	slices.Sort(factions)
	for _, f := range factions {
		parts = append(parts, fmt.Sprintf("• +%d reputation: %s", r.Rep[f], g.factionName(f)))
	}
	return strings.Join(parts, "\n")
}

func (g *Game) offerOption(p *Player, q *content.QuestDef) protocol.Option {
	label := "[Quest] " + q.Title
	o := protocol.Option{ID: "quest:view:" + q.ID, Label: label, Color: "#ffd060"}
	if q.Story {
		o.Color = "#ffb040"
		o.Label = "[Story] " + q.Title
	}
	if p.Ch.Level < q.Level {
		o.Label += fmt.Sprintf(" (level %d)", q.Level)
		o.Disabled = true
	}
	return o
}

// questInteract runs before an NPC's own menu: quest turn-ins first, then
// new quests on offer. Returns true when it opened a dialog.
func (g *Game) questInteract(p *Player, n *NPC) bool {
	c := p.Ch
	for i := 0; i < len(c.Quests); i++ {
		qs := &c.Quests[i]
		def := g.questDef(qs.ID)
		if def == nil || qs.Step >= len(def.Steps) {
			continue
		}
		st := def.Steps[qs.Step]
		if st.Kind != "talk" || !g.npcMatches(n, st.Role, st.Zone, st.Site) {
			continue
		}
		// Collected items must still be in the bag.
		for k := 0; k < qs.Step; k++ {
			if prev := def.Steps[k]; prev.Kind == "collect" && c.inv(g.pack).Count(prev.Item) < prev.Count {
				qs.Step, qs.Count = k, 0
				g.show(p, newDialog(n, "", n.Name, fmt.Sprintf("\"You've lost some of them? I need %d %s.\"", prev.Count, g.pack.Item(prev.Item).Name)).opt("", "I'll find more.").bye())
				return true
			}
		}
		qs.Step++
		qs.Count = 0
		text := ""
		if done := g.questAdvance(p, i); done != "" {
			text = done
		} else {
			text = fmt.Sprintf("%s — quest updated.\n\nNext: %s", def.Title, def.Steps[qs.Step].Text)
		}
		d := newDialog(n, "", n.Name, text)
		for _, q := range g.questOffers(p, n) {
			d.optx(g.offerOption(p, q))
		}
		g.show(p, d.opt("", "Continue.").bye())
		return true
	}
	if p.declined == nil || !p.declined[n.ID] {
		offers := g.questOffers(p, n)
		if len(offers) == 1 && c.Level >= offers[0].Level {
			g.questView(p, n, offers[0])
			return true
		}
		if len(offers) > 0 {
			d := newDialog(n, "", n.Name, n.Role.Greeting)
			for _, q := range offers {
				d.optx(g.offerOption(p, q))
			}
			g.show(p, d.opt("quest:later", "Something else.").bye())
			return true
		}
	}
	return false
}

func (g *Game) questView(p *Player, n *NPC, q *content.QuestDef) {
	text := "\"" + q.Text + "\"\n\n" + g.rewardText(q.Reward)
	d := newDialog(n, "", q.Title, text)
	if p.Ch.Level >= q.Level {
		d.optx(protocol.Option{ID: "quest:accept:" + q.ID, Label: "I'll do it.", Color: "#8aff8a"})
	}
	g.show(p, d.opt("quest:later", "Not now.").bye())
}

// questOption handles quest:* dialog choices.
func (g *Game) questOption(p *Player, n *NPC, opt string) {
	rest := strings.TrimPrefix(opt, "quest:")
	switch {
	case rest == "later":
		if p.declined == nil {
			p.declined = map[int64]bool{}
		}
		p.declined[n.ID] = true
		g.greet(p, n)
	case strings.HasPrefix(rest, "view:"):
		if q := g.questDef(strings.TrimPrefix(rest, "view:")); q != nil {
			g.questView(p, n, q)
		}
	case strings.HasPrefix(rest, "accept:"):
		id := strings.TrimPrefix(rest, "accept:")
		q := g.questDef(id)
		if q == nil || !slices.ContainsFunc(g.questOffers(p, n), func(o *content.QuestDef) bool { return o.ID == id }) || p.Ch.Level < q.Level {
			g.greet(p, n)
			return
		}
		if len(p.Ch.Quests) >= maxQuests {
			g.show(p, newDialog(n, "", n.Name, "Your journal is full. Finish or abandon a quest first (L).").bye())
			return
		}
		p.Ch.Quests = append(p.Ch.Quests, QuestState{ID: id})
		i := len(p.Ch.Quests) - 1
		g.addFx("level", p.Ch.X, p.Ch.Y, "New quest")
		g.questAdvance(p, i)
		text := fmt.Sprintf("Quest accepted: %s\n\n%s", q.Title, q.Steps[0].Text)
		d := newDialog(n, "", n.Name, text)
		for _, o := range g.questOffers(p, n) {
			d.optx(g.offerOption(p, o))
		}
		g.show(p, d.opt("", "Continue.").bye())
	}
}

// stepDone reports whether a non-talk step's goal is met.
func (g *Game) stepDone(p *Player, qs *QuestState, st content.QuestStep) bool {
	switch st.Kind {
	case "kill", "slay", "boss":
		return qs.Count >= max(1, st.Count)
	case "collect":
		return p.Ch.inv(g.pack).Count(st.Item) >= st.Count
	case "visit":
		if di, ok := g.pack.DungeonIndex(st.Dungeon); ok && di < len(g.world.Dungeons) {
			return g.world.Dungeons[di].Contains(p.Ch.X, p.Ch.Y)
		}
	}
	return false
}

// questAdvance skips finished steps and completes the quest when none are
// left. Returns the completion text, or "" if the quest goes on.
func (g *Game) questAdvance(p *Player, i int) string {
	qs := &p.Ch.Quests[i]
	def := g.questDef(qs.ID)
	if def == nil {
		return ""
	}
	moved := false
	for qs.Step < len(def.Steps) && g.stepDone(p, qs, def.Steps[qs.Step]) {
		qs.Step++
		qs.Count = 0
		moved = true
	}
	if qs.Step >= len(def.Steps) {
		return g.completeQuest(p, i)
	}
	if moved {
		p.system(fmt.Sprintf("Quest: %s — %s", def.Title, def.Steps[qs.Step].Text))
		g.addFx("loot", p.Ch.X, p.Ch.Y, "Quest updated")
	}
	g.ensureQuestTarget(p, qs)
	return ""
}

func (g *Game) completeQuest(p *Player, i int) string {
	c := p.Ch
	qs := c.Quests[i]
	def := g.questDef(qs.ID)
	c.Quests = append(c.Quests[:i], c.Quests[i+1:]...)
	c.DoneQuests = append(c.DoneQuests, def.ID)
	for _, st := range def.Steps {
		if st.Kind == "collect" {
			c.inv(g.pack).Remove(st.Item, st.Count)
		}
	}
	r := def.Reward
	c.Gold += r.Gold
	g.giveXP(p, r.XP)
	for id, q := range r.Items {
		if left := c.inv(g.pack).Add(id, q); left > 0 {
			g.dropOnGround(content.Stack{Item: id, Qty: left}, c.X, c.Y)
		}
	}
	for f, v := range r.Rep {
		g.changeRep(p, f, v)
	}
	msg := fmt.Sprintf("Quest complete: %s!\n\n%s", def.Title, g.rewardText(r))
	if r.Gear > 0 {
		gear := g.genGear(max(c.Level, def.Level), GearSpec{Quality: -1, Rarity: -1, MinRarity: r.Gear, RarityBoost: 1.5})
		if !c.inv(g.pack).AddGear(gear) {
			g.dropOnGround(content.Stack{Item: "gear:" + gear.Base, Qty: 1, G: gear}, c.X, c.Y)
		}
		msg += "\nYou receive " + gear.Name + "."
	}
	if r.Title != "" {
		c.Title = r.Title
	}
	g.addFx("level", c.X, c.Y, "Quest complete!")
	g.addFx("gold", c.X, c.Y, fmt.Sprintf("+%dg", r.Gold))
	p.system(fmt.Sprintf("Quest complete: %s (+%d gold, +%d XP).", def.Title, r.Gold, r.XP))
	if def.Story {
		g.broadcastSystem(fmt.Sprintf("%s completed the quest \"%s\".", p.Name, def.Title))
	}
	return msg
}

// ---- progress hooks

func (g *Game) questKill(p *Player, e *Enemy) {
	c := p.Ch
	for i := 0; i < len(c.Quests); i++ {
		qs := &c.Quests[i]
		def := g.questDef(qs.ID)
		if def == nil || qs.Step >= len(def.Steps) {
			continue
		}
		st := def.Steps[qs.Step]
		zoneOK := st.Zone == "" || e.Zone == g.zoneIdx(st.Zone)
		famOK := slices.Contains(st.Families, e.Fam.ID) || st.Family == e.Fam.ID
		switch {
		case st.Kind == "kill" && zoneOK && famOK:
			qs.Count++
			g.addFx("loot", c.X, c.Y, fmt.Sprintf("%s %d/%d", def.Title, qs.Count, st.Count))
		case st.Kind == "collect" && zoneOK && famOK:
			chance := st.Chance
			if chance <= 0 {
				chance = 1
			}
			if qs.Misses < 2 && rand.Float64() >= chance {
				qs.Misses++
				continue
			}
			qs.Misses = 0
			if left := c.inv(g.pack).Add(st.Item, 1); left > 0 {
				g.dropOnGround(content.Stack{Item: st.Item, Qty: 1}, e.X, e.Y)
			}
			g.addFx("loot", c.X, c.Y, fmt.Sprintf("%s %d/%d", g.pack.Item(st.Item).Name, c.inv(g.pack).Count(st.Item), st.Count))
		case st.Kind == "slay" && e.QuestOwner == p.ID && e.QuestKey == g.questKey(qs):
			qs.Count = 1
		default:
			continue
		}
		if done := g.questAdvance(p, i); done != "" {
			i--
		}
	}
}

func (g *Game) questBoss(p *Player, dungeon int) {
	c := p.Ch
	for i := 0; i < len(c.Quests); i++ {
		qs := &c.Quests[i]
		def := g.questDef(qs.ID)
		if def == nil || qs.Step >= len(def.Steps) {
			continue
		}
		st := def.Steps[qs.Step]
		if di, ok := g.pack.DungeonIndex(st.Dungeon); st.Kind == "boss" && ok && di == dungeon {
			qs.Count = 1
			if g.questAdvance(p, i) != "" {
				i--
			}
		}
	}
}

func (g *Game) questVisit(p *Player, dungeon int) {
	c := p.Ch
	for i := 0; i < len(c.Quests); i++ {
		if g.questAdvance(p, i) != "" {
			i--
		}
	}
	_ = dungeon
}

// ensureQuestTarget spawns a slay step's named enemy at its point of interest.
func (g *Game) ensureQuestTarget(p *Player, qs *QuestState) {
	def := g.questDef(qs.ID)
	if def == nil || qs.Step >= len(def.Steps) || def.Steps[qs.Step].Kind != "slay" {
		return
	}
	st := def.Steps[qs.Step]
	key := g.questKey(qs)
	for _, e := range g.enemies {
		if e.QuestOwner == p.ID && e.QuestKey == key {
			return
		}
	}
	x, y, ok := g.questPOI(st.POI, g.zoneIdx(st.Zone))
	if !ok {
		return
	}
	fam := g.pack.Family(st.Family)
	z := g.pack.Zones[g.zoneIdx(st.Zone)]
	rank := g.rankIndex(st.Rank)
	e := g.makeEnemy(fam, g.rollElement(fam, z.Elements), rank, max(def.Level+1, z.MinLevel+2), g.rollTraits(rank), x+1.5, y+1.5)
	e.Name = st.Name
	e.QuestOwner, e.QuestKey, e.Zone = p.ID, key, g.zoneIdx(st.Zone)
	e.Loot *= 2
	g.enemies[g.newID()] = e
}

func (g *Game) questPOI(kind string, zone int) (float64, float64, bool) {
	for _, poi := range g.world.POIs {
		if poi.Kind == kind && (zone < 0 || poi.Zone == zone) {
			return poi.X, poi.Y, true
		}
	}
	return 0, 0, false
}

func (g *Game) ensureQuestTargets(p *Player) {
	for i := range p.Ch.Quests {
		g.ensureQuestTarget(p, &p.Ch.Quests[i])
	}
}

// ---- views

func (g *Game) questViews(p *Player) []protocol.QuestView {
	out := []protocol.QuestView{}
	for _, qs := range p.Ch.Quests {
		def := g.questDef(qs.ID)
		if def == nil || qs.Step >= len(def.Steps) {
			continue
		}
		st := def.Steps[qs.Step]
		v := protocol.QuestView{ID: qs.ID, Title: def.Title, Step: st.Text, Story: def.Story}
		switch st.Kind {
		case "kill":
			v.Progress = fmt.Sprintf("%d/%d", qs.Count, st.Count)
		case "collect":
			v.Progress = fmt.Sprintf("%d/%d", min(st.Count, p.Ch.inv(g.pack).Count(st.Item)), st.Count)
		}
		out = append(out, v)
	}
	slices.SortStableFunc(out, func(a, b protocol.QuestView) int {
		if a.Story != b.Story {
			if a.Story {
				return -1
			}
			return 1
		}
		return 0
	})
	return out
}

func (g *Game) storyOpen(p *Player) bool {
	return !slices.Contains(p.Ch.DoneQuests, "ash_summons") && g.questIndex(p.Ch, "ash_summons") < 0
}

func (g *Game) nudgeStory(p *Player) {
	if !g.storyOpen(p) {
		return
	}
	p.system("King Radomir is waiting in Velhrad. Speak with him to begin the Ashen Crown.")
}

func (g *Game) hudHints(p *Player) []string {
	var hints []string
	if g.storyOpen(p) {
		hints = append(hints, "Speak with King Radomir in Velhrad")
	}
	for _, c := range p.Ch.Contracts {
		if c.Done {
			hints = append(hints, "A contract is complete — return to a town board")
			break
		}
	}
	return hints
}

func (g *Game) questMarks(p *Player) []protocol.Mark {
	var out []protocol.Mark
	if g.storyOpen(p) {
		if n := g.findNPC("king", "vale", 0); n != nil {
			out = append(out, protocol.Mark{X: n.X, Y: n.Y, Label: n.Name, Color: "#ffb040"})
		}
	}
	for _, qs := range p.Ch.Quests {
		def := g.questDef(qs.ID)
		if def == nil || qs.Step >= len(def.Steps) {
			continue
		}
		st := def.Steps[qs.Step]
		m := protocol.Mark{Label: def.Title, Color: "#ffcc33"}
		ok := false
		switch st.Kind {
		case "talk":
			if n := g.findNPC(st.Role, st.Zone, st.Site); n != nil {
				m.X, m.Y, ok = n.X, n.Y, true
			}
		case "slay":
			key := g.questKey(&qs)
			for _, e := range g.enemies {
				if e.QuestOwner == p.ID && e.QuestKey == key {
					m.X, m.Y, ok = e.X, e.Y, true
				}
			}
		case "boss", "visit":
			if di, found := g.pack.DungeonIndex(st.Dungeon); found && di < len(g.world.Dungeons) {
				d := g.world.Dungeons[di]
				if !d.Contains(p.Ch.X, p.Ch.Y) {
					m.X, m.Y, ok = d.SurfaceX, d.SurfaceY, true
				}
			}
		case "kill", "collect":
			if def.Giver.Site > 0 {
				poi := g.world.POIs[def.Giver.Site-1]
				m.X, m.Y, ok = poi.X, poi.Y, true
			}
		}
		if ok {
			out = append(out, m)
		}
	}
	return out
}

func (g *Game) questJournal(p *Player, d *dlg) {
	for _, qs := range p.Ch.Quests {
		def := g.questDef(qs.ID)
		if def == nil || qs.Step >= len(def.Steps) {
			continue
		}
		label := def.Title + " — " + def.Steps[qs.Step].Text
		color := "#ffd060"
		if def.Story {
			color = "#ffb040"
		}
		hint := def.Text
		d.optx(protocol.Option{ID: "qabandon:" + qs.ID, Label: label, Hint: hint, Color: color})
	}
}

func (g *Game) abandonQuest(p *Player, id string) {
	c := p.Ch
	if i := g.questIndex(c, id); i >= 0 {
		key := g.questKey(&c.Quests[i])
		c.Quests = append(c.Quests[:i], c.Quests[i+1:]...)
		for eid, e := range g.enemies {
			if e.QuestOwner == p.ID && e.QuestKey == key {
				delete(g.enemies, eid)
			}
		}
		p.system("Quest abandoned. You can take it again from the same person.")
	}
}

// ---- waystones and shrines

const attuneRange = 7.0

func (g *Game) tickDiscovery(p *Player) {
	c := p.Ch
	for i, ws := range g.world.Waystones {
		if slices.Contains(c.Waystones, i) || math.Abs(ws.X-c.X) > attuneRange || math.Abs(ws.Y-c.Y) > attuneRange {
			continue
		}
		if dist(ws.X, ws.Y, c.X, c.Y) < attuneRange {
			c.Waystones = append(c.Waystones, i)
			g.giveXP(p, 20+c.Level*5)
			g.addFx("level", ws.X, ws.Y, "Waystone attuned")
			p.system(fmt.Sprintf("Waystone discovered: %s. Use any waystone to travel here.", ws.Name))
		}
	}
}

func (g *Game) travelCost(p *Player, to int) int {
	ws := g.world.Waystones[to]
	return 5 + int(dist(p.Ch.X, p.Ch.Y, ws.X, ws.Y)/12)
}

func (g *Game) waystone(p *Player, n *NPC, opt string) {
	c := p.Ch
	if !slices.Contains(c.Waystones, n.Tier) && n.Tier >= 0 && n.Tier < len(g.world.Waystones) {
		c.Waystones = append(c.Waystones, n.Tier)
	}
	if s, ok := strings.CutPrefix(opt, "travel:"); ok {
		var to int
		fmt.Sscan(s, &to)
		if to < 0 || to >= len(g.world.Waystones) || !slices.Contains(c.Waystones, to) || to == n.Tier {
			return
		}
		if p.SinceHit < 4 {
			g.show(p, newDialog(n, "", n.Name, "The stone's glow flickers and dies. You cannot travel while in combat.").bye())
			return
		}
		cost := g.travelCost(p, to)
		free := c.inv(g.pack).Count("waystone_charm") > 0
		if !free && c.Gold < cost {
			g.show(p, newDialog(n, "", n.Name, fmt.Sprintf("The stone demands an offering of %d gold.", cost)).bye())
			return
		}
		if free {
			c.inv(g.pack).Remove("waystone_charm", 1)
		} else {
			c.Gold -= cost
		}
		ws := g.world.Waystones[to]
		g.addFx("cast", c.X, c.Y, "")
		c.X, c.Y = ws.X, ws.Y+0.6
		p.DirX, p.DirY = 0, 0
		g.forgetTarget(p.ID)
		if p.Pet != nil {
			p.Pet.X, p.Pet.Y = c.X, c.Y
		}
		g.addFx("cast", c.X, c.Y, ws.Name)
		g.closeDialog(p)
		p.system(fmt.Sprintf("The road folds. You arrive at %s.", ws.Name))
		return
	}
	text := n.Role.Greeting + "\n\nChoose a destination. Travel costs a small offering of gold, or a Waystone Charm."
	d := newDialog(n, "", "Waystone · "+n.Name, text)
	list := slices.Clone(c.Waystones)
	slices.Sort(list)
	for _, i := range list {
		if i == n.Tier || i >= len(g.world.Waystones) {
			continue
		}
		ws := g.world.Waystones[i]
		d.optx(protocol.Option{ID: fmt.Sprintf("travel:%d", i), Label: fmt.Sprintf("%s · %s (%dg)", ws.Name, g.pack.Zones[ws.Zone].Name, g.travelCost(p, i)), Color: "#9ac8ff"})
	}
	if len(d.Options) == 0 {
		d.Text += "\n\nYou have not attuned to any other waystone yet. Explore the world to find them."
	}
	g.show(p, d.bye())
}

func (g *Game) shrine(p *Player, n *NPC, opt string) {
	if opt == "pray" {
		if hasStatus(p.Ch.Statuses, "blessed") {
			g.show(p, newDialog(n, "", n.Name, "The idol is silent. Its blessing is already upon you.").bye())
			return
		}
		g.addStatus(&p.Ch.Statuses, "blessed", 1)
		g.healPlayer(p, p.S.MaxHP, true)
		p.Ch.Mana = p.S.MaxMana
		g.addFx("level", p.Ch.X, p.Ch.Y, "Blessed")
		g.show(p, newDialog(n, "", n.Name, "Warmth floods through you. Your wounds close and the road ahead seems brighter. (Blessed: +15% XP, regeneration, magic find, defense for 15 minutes.)").bye())
		return
	}
	g.show(p, newDialog(n, "", n.Name, n.Role.Greeting).opt("pray", "Kneel and pray.").bye())
}
