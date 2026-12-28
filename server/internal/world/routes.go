package world

import (
	"container/heap"
)

type gridPoint struct{ x, y int }

var neighbors = [4]gridPoint{{1, 0}, {-1, 0}, {0, 1}, {0, -1}}

type roadStep struct{ index, priority int }
type roadQueue []roadStep

func (q roadQueue) Len() int           { return len(q) }
func (q roadQueue) Less(i, j int) bool { return q[i].priority < q[j].priority }
func (q roadQueue) Swap(i, j int)      { q[i], q[j] = q[j], q[i] }
func (q *roadQueue) Push(v any)        { *q = append(*q, v.(roadStep)) }
func (q *roadQueue) Pop() any {
	tail := len(*q) - 1
	v := (*q)[tail]
	*q = (*q)[:tail]
	return v
}

// The trade network has a western fork, a logging route over the northern
// pass and an eastern route between the stone quarries and desert markets.
func (w *World) layRoads() {
	c := w.Size / 2
	gate := int(w.Towns[0].R) + 9
	w.road(float64(c-gate), float64(c), float64(c+gate), float64(c), 2)
	w.road(float64(c), float64(c-gate), float64(c), float64(c+gate), 2)

	byID := make(map[string]gridPoint, len(w.Towns))
	for i, town := range w.Towns {
		byID[w.pack.Zones[i].ID] = gridPoint{int(town.X), int(town.Y)}
	}
	network := [][2]string{
		{"vale", "weald"}, {"vale", "mire"}, {"vale", "dunes"},
		{"weald", "peaks"}, {"dunes", "ash"}, {"peaks", "ash"},
		{"vale", "coast"}, {"vale", "taiga"}, {"vale", "savanna"},
		{"weald", "coast"}, {"peaks", "taiga"}, {"peaks", "highland"},
		{"ash", "highland"}, {"ash", "badlands"}, {"dunes", "savanna"},
		{"dunes", "badlands"}, {"mire", "coast"}, {"mire", "savanna"},
	}
	for _, link := range network {
		start, startOK := byID[link[0]]
		end, endOK := byID[link[1]]
		if !startOK || !endOK || start == end {
			continue
		}
		if link[0] == "vale" {
			dx, dy := end.x-c, end.y-c
			if abs(dx) >= abs(dy) {
				start = gridPoint{c + gate*dx/abs(dx), c}
			} else {
				start = gridPoint{c, c + gate*dy/abs(dy)}
			}
		}
		route := w.routeRoad(start, end)
		for i, p := range route {
			w.paveRoute(p)
			if i+1 < len(route) {
				q := route[i+1]
				side := gridPoint{p.x + abs(q.y-p.y), p.y + abs(q.x-p.x)}
				w.paveRoute(side)
			}
		}
	}
}

// A* prefers existing roadbeds and dry open valleys. Water can be crossed
// over a bridge only where opposing banks lie within a short span.
func (w *World) routeRoad(start, end gridPoint) []gridPoint {
	n := w.Size
	toIndex := func(p gridPoint) int { return p.y*n + p.x }
	goal, first := toIndex(end), toIndex(start)
	costs := make([]int, n*n)
	from := make([]int, n*n)
	closed := make([]bool, n*n)
	distance := func(p gridPoint) int { return abs(p.x-end.x) + abs(p.y-end.y) }
	queue := roadQueue{{first, distance(start)}}
	for queue.Len() > 0 {
		at := heap.Pop(&queue).(roadStep).index
		if closed[at] {
			continue
		}
		if at == goal {
			var route []gridPoint
			for i := goal; ; i = from[i] {
				route = append(route, gridPoint{i % n, i / n})
				if i == first {
					return route
				}
			}
		}
		closed[at] = true
		p := gridPoint{at % n, at / n}
		for _, d := range neighbors {
			q := gridPoint{p.x + d.x, p.y + d.y}
			if !w.InBounds(q.x, q.y) {
				continue
			}
			i := toIndex(q)
			if closed[i] {
				continue
			}
			step := w.roadCost(q)
			next := costs[at] + step
			if step == 0 || (costs[i] > 0 && costs[i] <= next) {
				continue
			}
			costs[i], from[i] = next, at
			heap.Push(&queue, roadStep{i, next + distance(q)})
		}
	}
	return nil
}

func (w *World) roadCost(p gridPoint) int {
	switch w.at(p.x, p.y) {
	case Road, Bridge, Cobble:
		return 1
	case Grass, Sand, Ash, Heather, Steppe, Pebble, Clay:
		return 3
	case Forest, Snow, Taiga:
		return 5
	case Rocky, Swamp:
		return 8
	case Water:
		if w.bridgeSpan(p, gridPoint{1, 0}) || w.bridgeSpan(p, gridPoint{0, 1}) {
			return 17
		}
	}
	return 0
}

func (w *World) bridgeSpan(p, axis gridPoint) bool {
	banks := 0
	for _, sign := range [2]int{-1, 1} {
		found := false
		for d := 1; d <= 13; d++ {
			x, y := p.x+axis.x*sign*d, p.y+axis.y*sign*d
			if !w.InBounds(x, y) {
				break
			}
			terrain := w.at(x, y)
			if terrain != Water && terrain != Bridge {
				banks += d
				found = terrain != Lava
				break
			}
		}
		if !found {
			return false
		}
	}
	return banks <= 14
}

func (w *World) paveRoute(p gridPoint) {
	if !w.InBounds(p.x, p.y) {
		return
	}
	switch w.at(p.x, p.y) {
	case Lava, Wall, CityWall, Building, Bridge, Portal, Chest:
	case Water:
		if w.bridgeSpan(p, gridPoint{1, 0}) || w.bridgeSpan(p, gridPoint{0, 1}) {
			w.set(p.x, p.y, Bridge)
		}
	default:
		w.set(p.x, p.y, Road)
	}
}

// A short trail connects an inhabited site to its nearest trade route.
func (w *World) joinRoad(x, y int, roadDistance int) {
	if roadDistance <= 0 || roadDistance > 22 {
		return
	}
	start := gridPoint{x, y}
	best, found := 30, false
	var end gridPoint
	for row := y - 22; row <= y+22; row++ {
		for col := x - 22; col <= x+22; col++ {
			steps := abs(col-x) + abs(row-y)
			if steps < best && w.InBounds(col, row) && w.at(col, row) == Road {
				end, best, found = gridPoint{col, row}, steps, true
			}
		}
	}
	if !found {
		return
	}
	path := w.routeRoad(start, end)
	if len(path) <= 38 {
		for _, point := range path {
			w.paveRoute(point)
		}
	}
}

// roadDistances is a distance field for attaching inhabited sites to the
// trade roads while keeping secluded ruins and dens farther out.
func (w *World) roadDistances() []int {
	n := w.Size
	distances := make([]int, n*n)
	queue := make([]int, 0, n*n)
	for i, t := range w.Terrain {
		distances[i] = -1
		if t == Road || t == Bridge {
			queue = append(queue, i)
			distances[i] = 0
		}
	}
	for next := 0; next < len(queue); next++ {
		i := queue[next]
		for _, d := range neighbors {
			x, y := i%n+d.x, i/n+d.y
			if !w.InBounds(x, y) {
				continue
			}
			j := w.Index(x, y)
			if distances[j] < 0 {
				distances[j] = distances[i] + 1
				queue = append(queue, j)
			}
		}
	}
	return distances
}
