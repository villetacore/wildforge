package game

import (
	"slices"
	"strings"
	"testing"

	"github.com/villetacore/wildforge/server/internal/protocol"
)

func talkOpt(g *Game, p *Player, n *NPC, opt string) {
	g.talk(p, protocol.ClientMsg{T: "talk", NPC: n.ID, Opt: opt})
}

func killFor(g *Game, p *Player, fam string, zone int) {
	f := g.pack.Family(fam)
	e := g.makeEnemy(f, g.pack.Element("none"), 1, 3, nil, p.Ch.X+1, p.Ch.Y)
	e.Zone = zone
	id := g.newID()
	g.enemies[id] = e
	g.killEnemy(p, id, e)
}

func npcIn(g *Game, role string, zone int) *NPC {
	for _, n := range g.npcs {
		if n.Role.ID == role && n.Town == zone && n.Site == 0 {
			return n
		}
	}
	return nil
}

func TestStoryQuestChainOpening(t *testing.T) {
	g, p := newTestGame(t)
	p.Ch.Level = 3
	king, libuse := npcOfRole(g, "king"), npcIn(g, "trainer", 0)
	if king == nil || libuse == nil || !strings.Contains(libuse.Name, "Libuse") {
		t.Fatalf("king %v / Libuse %v missing", king, libuse)
	}
	drain(p)
	standAt(p, king)
	g.talkTo(p, king)
	d := lastDialog(t, p)
	if _, ok := hasOption(d, "quest:accept:ash_summons"); !ok {
		t.Fatalf("king does not offer the story: %+v", d)
	}
	talkOpt(g, p, king, "quest:accept:ash_summons")
	if len(p.Ch.Quests) != 1 || len(g.questViews(p)) != 1 || len(g.questMarks(p)) != 1 {
		t.Fatal("quest not tracked")
	}
	gold := p.Ch.Gold
	standAt(p, libuse)
	g.talkTo(p, libuse)
	d = lastDialog(t, p)
	if !slices.Contains(p.Ch.DoneQuests, "ash_summons") || p.Ch.Gold <= gold {
		t.Fatalf("talk step did not complete the quest: %+v", p.Ch.Quests)
	}
	if _, ok := hasOption(d, "quest:view:ash_tokens"); !ok {
		t.Fatalf("Libuse should offer the next quest: %+v", d.Options)
	}
	talkOpt(g, p, libuse, "quest:accept:ash_tokens")
	if p.Ch.Quests[0].ID != "ash_tokens" {
		t.Fatal("ash_tokens not accepted")
	}
	for i := 0; i < 60 && p.Ch.inv(g.pack).Count("ashen_token") < 5; i++ {
		killFor(g, p, "bandit", 0)
	}
	if p.Ch.Quests[0].Step != 1 {
		t.Fatalf("collect step not done: %+v tokens=%d", p.Ch.Quests[0], p.Ch.inv(g.pack).Count("ashen_token"))
	}
	standAt(p, libuse)
	g.talkTo(p, libuse)
	if !slices.Contains(p.Ch.DoneQuests, "ash_tokens") || p.Ch.inv(g.pack).Count("ashen_token") != 0 {
		t.Fatal("turn-in did not take the tokens and complete")
	}
	// The herald quest spawns a named target in the Weald once Lada is found.
	p.Ch.Level = 6
	talkOpt(g, p, libuse, "quest:accept:ash_herald")
	weald := g.zoneIdx("weald")
	lada := npcIn(g, "quartermaster", weald)
	standAt(p, lada)
	g.talkTo(p, lada)
	var herald int64
	for id, e := range g.enemies {
		if e.QuestOwner == p.ID && e.Name == "Ashborn Herald Morrow" {
			herald = id
		}
	}
	if herald == 0 {
		t.Fatal("herald not spawned")
	}
	g.killEnemy(p, herald, g.enemies[herald])
	g.talkTo(p, lada)
	if !slices.Contains(p.Ch.DoneQuests, "ash_herald") {
		t.Fatalf("herald quest incomplete: %+v", p.Ch.Quests)
	}
	// The abbey boss credits the boss step.
	p.Ch.Level = 9
	talkOpt(g, p, lada, "quest:accept:ash_abbey")
	di, _ := g.pack.DungeonIndex("mire")
	g.questBoss(p, di)
	if q := p.Ch.Quests[g.questIndex(p.Ch, "ash_abbey")]; q.Step != 1 {
		t.Fatalf("boss step not credited: %+v", q)
	}
}

func TestSideQuestsFromPointsOfInterest(t *testing.T) {
	g, p := newTestGame(t)
	if len(g.sideQuests) < 15 {
		t.Fatalf("only %d side quests", len(g.sideQuests))
	}
	var farmer *NPC
	for _, n := range g.npcs {
		if n.Role.ID == "farmer" && n.Site > 0 {
			farmer = n
			break
		}
	}
	if farmer == nil {
		t.Fatal("no farmer at a farmstead")
	}
	p.Ch.Level = 30
	drain(p)
	standAt(p, farmer)
	g.talkTo(p, farmer)
	d := lastDialog(t, p)
	opt, ok := hasOption(d, "quest:accept:side:")
	if !ok {
		t.Fatalf("farmer offers no quest: %+v", d)
	}
	talkOpt(g, p, farmer, opt.ID)
	def := g.questDef(p.Ch.Quests[0].ID)
	st := def.Steps[0]
	for range st.Count {
		killFor(g, p, st.Families[0], farmer.Town)
	}
	gold := p.Ch.Gold
	g.talkTo(p, farmer)
	if len(p.Ch.Quests) != 0 || p.Ch.Gold <= gold {
		t.Fatalf("side quest not completed: %+v", p.Ch.Quests)
	}
	// Declining stops the nagging until the next login.
	for _, n := range g.npcs {
		if n.Role.ID == "hunter" && n.Site > 0 {
			standAt(p, n)
			g.talkTo(p, n)
			talkOpt(g, p, n, "quest:later")
			drain(p)
			g.talkTo(p, n)
			if _, ok := hasOption(lastDialog(t, p), "quest:"); ok {
				t.Fatal("declined offer shown again")
			}
			break
		}
	}
}

func TestWaystonesDiscoverAndTravel(t *testing.T) {
	g, p := newTestGame(t)
	if len(g.world.Waystones) < 8 {
		t.Fatalf("%d waystones", len(g.world.Waystones))
	}
	far := g.world.Waystones[3]
	p.Ch.X, p.Ch.Y = far.X+1, far.Y
	g.tickDiscovery(p)
	home := g.world.Waystones[0]
	p.Ch.X, p.Ch.Y = home.X, home.Y
	g.tickDiscovery(p)
	if !slices.Contains(p.Ch.Waystones, 3) || !slices.Contains(p.Ch.Waystones, 0) {
		t.Fatalf("not discovered: %v", p.Ch.Waystones)
	}
	var stone *NPC
	for _, n := range g.npcs {
		if n.Role.ID == "waystone" && n.Tier == 0 {
			stone = n
		}
	}
	standAt(p, stone)
	p.SinceHit = 99
	p.Ch.Gold = 500
	drain(p)
	g.talkTo(p, stone)
	if _, ok := hasOption(lastDialog(t, p), "travel:3"); !ok {
		t.Fatal("no travel option")
	}
	talkOpt(g, p, stone, "travel:3")
	if dist(p.Ch.X, p.Ch.Y, far.X, far.Y) > 2 || p.Ch.Gold >= 500 {
		t.Fatalf("travel failed: at %.1f,%.1f gold %d", p.Ch.X, p.Ch.Y, p.Ch.Gold)
	}
}

func TestCampsAndWorldEvents(t *testing.T) {
	g, p := newTestGame(t)
	if len(g.camps) < 10 {
		t.Fatalf("%d camps", len(g.camps))
	}
	c := g.camps[0]
	gold := p.Ch.Gold
	for id := range c.alive {
		g.killEnemy(p, id, g.enemies[id])
	}
	if c.respawn <= 0 || p.Ch.Gold <= gold {
		t.Fatal("clearing a camp gives no reward")
	}
	for _, kind := range []string{"raid", "rift", "bloodmoon"} {
		if !g.startEvent(kind) {
			t.Fatalf("event %s did not start", kind)
		}
		if len(g.eventViews()) != 1 {
			t.Fatal("event not visible")
		}
		if kind != "bloodmoon" {
			for id := range g.event.IDs {
				g.killEnemy(p, id, g.enemies[id])
			}
			if g.event != nil {
				t.Fatalf("%s not over after killing everything", kind)
			}
		} else {
			g.event.T = 0.01
			g.tickEvents()
			if g.event != nil {
				t.Fatal("blood moon did not set")
			}
		}
	}
	// The treasure imp spawns near a player in the wilds and runs.
	p.Ch.X, p.Ch.Y = g.world.POIs[0].X, g.world.POIs[0].Y+5
	if !g.startEvent("goblin") {
		t.Fatal("goblin did not start")
	}
	e := g.enemies[g.event.Boss]
	d0 := dist(e.X, e.Y, p.Ch.X, p.Ch.Y)
	for range 20 {
		g.tickEnemies()
	}
	if dist(e.X, e.Y, p.Ch.X, p.Ch.Y) <= d0 {
		t.Fatal("treasure imp does not flee")
	}
}

func TestWhisper(t *testing.T) {
	g, p := newTestGame(t)
	out := make(chan []byte, 64)
	g.join(event{kind: evJoin, id: 2, name: "bob", out: out})
	for len(out) > 0 {
		<-out
	}
	g.chat(p, "/w bob psst")
	got := string(<-out)
	if !strings.Contains(got, `"whisper":true`) || !strings.Contains(got, "psst") {
		t.Fatalf("whisper: %s", got)
	}
}

func TestStoryOnboardingMarksTheKing(t *testing.T) {
	g, p := newTestGame(t)
	if !g.storyOpen(p) {
		t.Fatal("a new character should still have the opening story")
	}
	marks := g.questMarks(p)
	if len(marks) == 0 {
		t.Fatal("expected a map mark for the king")
	}
	king := npcOfRole(g, "king")
	if king == nil || marks[0].X != king.X || marks[0].Y != king.Y {
		t.Fatalf("king mark = %+v, king = %+v", marks, king)
	}
	hints := g.hudHints(p)
	if len(hints) == 0 || hints[0] != "Speak with King Radomir in Velhrad" {
		t.Fatalf("hints = %v", hints)
	}
}

func TestCollectQuestPityGuaranteesDrop(t *testing.T) {
	g, p := newTestGame(t)
	p.Ch.Level = 3
	king, libuse := npcOfRole(g, "king"), npcIn(g, "trainer", 0)
	drain(p)
	standAt(p, king)
	g.talkTo(p, king)
	talkOpt(g, p, king, "quest:accept:ash_summons")
	standAt(p, libuse)
	g.talkTo(p, libuse)
	talkOpt(g, p, libuse, "quest:accept:ash_tokens")
	if len(p.Ch.Quests) == 0 || p.Ch.Quests[0].ID != "ash_tokens" {
		t.Fatalf("ash_tokens not accepted: %+v", p.Ch.Quests)
	}
	p.Ch.Quests[0].Misses = 2
	before := p.Ch.inv(g.pack).Count("ashen_token")
	killFor(g, p, "bandit", 0)
	if got := p.Ch.inv(g.pack).Count("ashen_token"); got != before+1 {
		t.Fatalf("pity drop failed: tokens %d -> %d", before, got)
	}
	if p.Ch.Quests[0].Misses != 0 {
		t.Fatalf("misses not reset: %+v", p.Ch.Quests[0])
	}
}
