package world

import (
	"math"
	"testing"
)

func TestPointsOfInterest(t *testing.T) {
	pack := loadPack(t)
	for _, seed := range []uint32{1, 7, 1337} {
		w := Generate(seed, pack)
		perZone := map[int]int{}
		kinds := map[string]bool{}
		for _, p := range w.POIs {
			perZone[p.Zone]++
			kinds[pack.Zones[p.Zone].ID+":"+p.Kind] = true
			if _, inTown := w.TownAt(p.X, p.Y); inTown || w.Underground(p.X, p.Y) {
				t.Fatalf("seed %d: %s %q inside a town or dungeon", seed, p.Kind, p.Name)
			}
		}
		for zi := range pack.Zones {
			if perZone[zi] < 5 {
				t.Errorf("seed %d: zone %s has only %d points of interest", seed, pack.Zones[zi].ID, perZone[zi])
			}
		}
		for _, need := range []string{"mire:witch_hut", "weald:cult_camp", "mire:rift", "ash:rift", "vale:mine"} {
			if !kinds[need] {
				t.Errorf("seed %d: missing %s", seed, need)
			}
		}
		for i, d := range w.Dungeons {
			if d.SurfaceX == 0 || w.Underground(d.SurfaceX, d.SurfaceY) {
				t.Fatalf("seed %d: %s has no surface entrance", seed, d.Name)
			}
			if w.Portals[2*i].X != d.SurfaceX || w.Terrain[w.Index(int(d.SurfaceX), int(d.SurfaceY))] != Portal {
				t.Fatalf("seed %d: %s entrance not linked", seed, d.Name)
			}
			for _, tw := range w.Towns {
				cx := math.Max(float64(d.X0), math.Min(tw.X, float64(d.X0+d.Size)))
				cy := math.Max(float64(d.Y0), math.Min(tw.Y, float64(d.Y0+d.Size)))
				if math.Hypot(cx-tw.X, cy-tw.Y) < tw.R+4 {
					t.Fatalf("seed %d: %s overlaps %s", seed, d.Name, tw.Name)
				}
			}
		}
		if len(w.Waystones) < len(w.Towns)+4 {
			t.Errorf("seed %d: only %d waystones", seed, len(w.Waystones))
		}
		for _, s := range w.NPCSpots {
			if !w.Free(s.X, s.Y) {
				t.Errorf("seed %d: %s stands in a wall at %.1f,%.1f", seed, s.Role, s.X, s.Y)
			}
		}
		roads := 0
		for _, s := range w.NPCSpots {
			if s.Role == "warden" || s.Role == "peddler" {
				roads++
			}
		}
		if roads < 4 {
			t.Errorf("seed %d: only %d road NPCs", seed, roads)
		}
	}
}
