package callouts

import (
	"fmt"
	"math/rand/v2"
	"strings"
	"sync"
	"time"

	"moonrise/server/internal/market"
)

type Callout struct {
	ID     uint64
	TS     int64
	Author string
	Long   bool
	Sym    string
	Entry  int64
	Target int64
}

func (c Callout) Line() string {
	side := "S"
	if c.Long {
		side = "L"
	}
	return fmt.Sprintf("c %d %d %s %s %s %d %d\n", c.ID, c.TS, c.Author, side, c.Sym, c.Entry, c.Target)
}

var mockAuthors = []string{"ren", "juno", "kai", "sable", "oto"}

type Mock struct {
	mu     sync.Mutex
	items  []Callout
	next   uint64
	rng    *rand.Rand
	prices *market.Mock
}

func NewMock(seed uint64, prices *market.Mock, now time.Time) *Mock {
	m := &Mock{rng: rand.New(rand.NewPCG(seed, 7)), prices: prices}
	for i := range 6 {
		m.add(now.Add(-time.Duration(6-i) * 17 * time.Minute))
	}
	return m
}

func (m *Mock) add(at time.Time) Callout {
	qs := m.prices.Quotes()
	q := qs[m.rng.IntN(len(qs))]
	long := m.rng.IntN(3) > 0
	pct := 0.02 + m.rng.Float64()*0.06
	target := int64(float64(q.Price) * (1 + pct))
	if !long {
		target = int64(float64(q.Price) * (1 - pct))
	}
	m.next++
	c := Callout{ID: m.next, TS: at.Unix(), Author: mockAuthors[m.rng.IntN(len(mockAuthors))], Long: long, Sym: q.Sym, Entry: q.Price, Target: target}
	m.items = append(m.items, c)
	if len(m.items) > 50 {
		m.items = m.items[len(m.items)-50:]
	}
	return c
}

const maxCents = 100_000_000_000

func validSym(s string) bool {
	if len(s) < 1 || len(s) > 8 {
		return false
	}
	for _, r := range s {
		if !(r >= 'A' && r <= 'Z' || r >= '0' && r <= '9' || r == '.' || r == '-') {
			return false
		}
	}
	return true
}

func ParsePost(line, author string, id uint64, at time.Time) (Callout, bool) {
	f := strings.Fields(line)
	if len(f) != 8 || f[0] != "c" || (f[4] != "L" && f[4] != "S") || !validSym(f[5]) {
		return Callout{}, false
	}
	var entry, target int64
	if _, err := fmt.Sscanf(f[6]+" "+f[7], "%d %d", &entry, &target); err != nil {
		return Callout{}, false
	}
	if entry < 1 || entry > maxCents || target < 1 || target > maxCents {
		return Callout{}, false
	}
	long := f[4] == "L"
	if long && target <= entry || !long && target >= entry {
		return Callout{}, false
	}
	return Callout{ID: id, TS: at.Unix(), Author: author, Long: long, Sym: f[5], Entry: entry, Target: target}, true
}

func (m *Mock) Post(line, author string, at time.Time) (Callout, bool) {
	m.mu.Lock()
	defer m.mu.Unlock()
	c, ok := ParsePost(line, author, m.next+1, at)
	if !ok {
		return Callout{}, false
	}
	m.next++
	m.items = append(m.items, c)
	if len(m.items) > 50 {
		m.items = m.items[len(m.items)-50:]
	}
	return c, true
}

func (m *Mock) New(at time.Time) string {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.add(at).Line()
}

func (m *Mock) Snapshot() string {
	m.mu.Lock()
	defer m.mu.Unlock()
	var b strings.Builder
	for _, c := range m.items {
		b.WriteString(c.Line())
	}
	return b.String()
}
