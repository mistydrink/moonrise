package market

import (
	"fmt"
	"math/rand/v2"
	"strings"
	"sync"
)

type Quote struct {
	Sym   string
	Price int64
	Open  int64
}

var mockSymbols = []Quote{
	{"NVDA", 18240, 0}, {"AAPL", 23410, 0}, {"MSFT", 47215, 0}, {"TSLA", 34120, 0},
	{"AMD", 16488, 0}, {"META", 71230, 0}, {"AMZN", 22875, 0}, {"PLTR", 15160, 0},
	{"SPY", 66810, 0}, {"QQQ", 59344, 0},
}

type Mock struct {
	mu     sync.Mutex
	quotes []Quote
	rng    *rand.Rand
}

func NewMock(seed uint64) *Mock {
	m := &Mock{rng: rand.New(rand.NewPCG(seed, seed^0x9e3779b97f4a7c15))}
	for _, q := range mockSymbols {
		q.Open = q.Price
		q.Price += int64(float64(q.Price) * (m.rng.Float64() - 0.5) * 0.04)
		m.quotes = append(m.quotes, q)
	}
	return m
}

func line(q Quote) string {
	return fmt.Sprintf("t %s %d %d\n", q.Sym, q.Price, q.Open)
}

func (m *Mock) Quotes() []Quote {
	m.mu.Lock()
	defer m.mu.Unlock()
	return append([]Quote(nil), m.quotes...)
}

func (m *Mock) Snapshot() string {
	var b strings.Builder
	for _, q := range m.Quotes() {
		b.WriteString(line(q))
	}
	return b.String()
}

func (m *Mock) Step() string {
	m.mu.Lock()
	defer m.mu.Unlock()
	var b strings.Builder
	for range 1 + m.rng.IntN(4) {
		q := &m.quotes[m.rng.IntN(len(m.quotes))]
		move := int64(float64(q.Price) * m.rng.NormFloat64() * 0.0012)
		if move == 0 {
			move = int64(m.rng.IntN(3) - 1)
		}
		if q.Price+move > 1 {
			q.Price += move
		}
		b.WriteString(line(*q))
	}
	return b.String()
}
