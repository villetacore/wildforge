package world

import "testing"

func TestTradeRoadsConnectAllTowns(t *testing.T) {
	w := Generate(1337, loadPack(t))
	n := w.Size
	start := w.Index(int(w.SpawnX), int(w.SpawnY))
	seen := map[int]bool{start: true}
	queue := []int{start}
	for i := 0; i < len(queue); i++ {
		x, y := queue[i]%n, queue[i]/n
		for _, d := range neighbors {
			nx, ny := x+d.x, y+d.y
			if !w.InBounds(nx, ny) {
				continue
			}
			at := w.Index(nx, ny)
			if seen[at] {
				continue
			}
			switch w.Terrain[at] {
			case Road, Bridge, Cobble:
				seen[at] = true
				queue = append(queue, at)
			}
		}
	}
	for _, town := range w.Towns {
		x, y := int(town.X), int(town.Y)
		connected := false
		for dy := -5; dy <= 5 && !connected; dy++ {
			for dx := -5; dx <= 5; dx++ {
				if seen[w.Index(x+dx, y+dy)] {
					connected = true
					break
				}
			}
		}
		if !connected {
			t.Errorf("%s has no continuous road connection to Velhrad", town.Name)
		}
	}
}
