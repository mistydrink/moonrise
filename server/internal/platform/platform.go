package platform

import (
	"math"
	"math/rand/v2"
	"sync"
	"time"
)

type Stat struct {
	N       int     `json:"n"`
	WinRate float64 `json:"winRate"`
	PF      float64 `json:"pf"`
	Net     float64 `json:"net"`
	AvgR    float64 `json:"avgR"`
}

type Trade struct {
	ID     int     `json:"id"`
	TS     int64   `json:"ts"`
	Sym    string  `json:"sym"`
	Long   bool    `json:"long"`
	Qty    int     `json:"qty"`
	Entry  float64 `json:"entry"`
	Exit   float64 `json:"exit"`
	R      float64 `json:"r"`
	PnL    float64 `json:"pnl"`
	Setup  string  `json:"setup"`
	Source string  `json:"source"`
}

type Check struct {
	Name string `json:"name"`
	OK   bool   `json:"ok"`
}

type Event struct {
	TS   int64  `json:"ts"`
	Kind string `json:"kind"`
	Text string `json:"text"`
}

type Overview struct {
	Strategy string    `json:"strategy"`
	Backtest Stat      `json:"backtest"`
	Equity   []float64 `json:"equity"`
	TradeR   []float64 `json:"tradeR"`
	Rolling  []float64 `json:"rolling"`
	MaxDDR   float64   `json:"maxDdR"`
	Forward  Forward   `json:"forward"`
	Live     Live      `json:"live"`
	Events   []Event   `json:"events"`
}

type Forward struct {
	Since   string  `json:"since"`
	Closed  int     `json:"closed"`
	Target  int     `json:"target"`
	ExpectR float64 `json:"expectR"`
	PerMo   float64 `json:"perMonth"`
	Balance float64 `json:"balance"`
	Open    *Trade  `json:"open"`
}

type Live struct {
	State string  `json:"state"`
	Gate  []Check `json:"gate"`
}

type Run struct {
	ID     string  `json:"id"`
	Name   string  `json:"name"`
	Frame  string  `json:"frame"`
	N      int     `json:"n"`
	Win    float64 `json:"win"`
	Net    float64 `json:"net"`
	PF     float64 `json:"pf"`
	Months string  `json:"months"`
}

type Finalist struct {
	Rank     int     `json:"rank"`
	TrainN   int     `json:"trainN"`
	TrainWin float64 `json:"trainWin"`
	TrainNet float64 `json:"trainNet"`
	TestN    int     `json:"testN"`
	TestWin  float64 `json:"testWin"`
	TestNet  float64 `json:"testNet"`
	TestPF   float64 `json:"testPf"`
	Verdict  string  `json:"verdict"`
	Promoted bool    `json:"promoted"`
}

type MarketR struct {
	Sym  string  `json:"sym"`
	N    int     `json:"n"`
	Win  float64 `json:"win"`
	PF   float64 `json:"pf"`
	AvgR float64 `json:"avgR"`
}

type MonteCarlo struct {
	Years      int     `json:"years"`
	TradesYear int     `json:"tradesPerYear"`
	LosingYear float64 `json:"losingYear"`
	MedianR    float64 `json:"medianR"`
	P5R        float64 `json:"p5R"`
	P95R       float64 `json:"p95R"`
	MedianDDR  float64 `json:"medianDdR"`
	P95DDR     float64 `json:"p95DdR"`
}

type Backtests struct {
	Runs       []Run      `json:"runs"`
	Finalists  []Finalist `json:"finalists"`
	Markets    []MarketR  `json:"markets"`
	MonteCarlo MonteCarlo `json:"monteCarlo"`
	Tried      int        `json:"tried"`
	Qualified  int        `json:"qualified"`
	P          float64    `json:"p"`
}

type Market struct {
	Sym   string    `json:"sym"`
	Corr  float64   `json:"corr"`
	Div   float64   `json:"div"`
	Setup bool      `json:"setup"`
	Side  string    `json:"side"`
	Score int       `json:"score"`
	Close []float64 `json:"close"`
}

type Candles struct {
	Sym    string    `json:"sym"`
	Frame  string    `json:"frame"`
	OHLC   []float64 `json:"ohlc"`
	EMA    []float64 `json:"ema"`
	Setups []int     `json:"setups"`
}

type Model struct {
	Role   string  `json:"role"`
	Name   string  `json:"name"`
	Frame  string  `json:"frame"`
	Stat   Stat    `json:"stat"`
	Gates  []Check `json:"gates"`
	Status string  `json:"status"`
}

type Risk struct {
	Hard    []Limit  `json:"hard"`
	Limits  []Limit  `json:"limits"`
	Kill    bool     `json:"kill"`
	Allowed []string `json:"allowed"`
}

type Limit struct {
	Key   string  `json:"key"`
	Name  string  `json:"name"`
	Value float64 `json:"value"`
	Unit  string  `json:"unit"`
}

var symbols = []struct {
	sym   string
	price float64
	vol   float64
	beta  float64
}{
	{"MNQ", 24850, 0.0042, 1.0},
	{"NQ", 24850, 0.0042, 0.99},
	{"ES", 6890, 0.0031, 0.86},
	{"YM", 47900, 0.0028, 0.71},
	{"RTY", 2480, 0.0047, 0.64},
}

type Store struct {
	mu   sync.Mutex
	kill bool
	seed uint64
	now  time.Time
}

func NewStore(seed uint64, now time.Time) *Store {
	return &Store{seed: seed, now: now}
}

func (s *Store) Kill() bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.kill
}

func (s *Store) SetKill(v bool) {
	s.mu.Lock()
	s.kill = v
	s.mu.Unlock()
}

func round(v float64, d int) float64 {
	p := math.Pow(10, float64(d))
	return math.Round(v*p) / p
}

func (s *Store) backtestTrades() []Trade {
	rng := rand.New(rand.NewPCG(s.seed, 96))
	const n, wins = 96, 58
	const grossLoss = 3766 / 0.47
	const grossWin = grossLoss + 3766
	win := make([]bool, n)
	for _, i := range rng.Perm(n)[:wins] {
		win[i] = true
	}
	raw := make([]float64, n)
	var sw, sl float64
	for i := range raw {
		raw[i] = 0.6 + rng.Float64()*0.8
		if win[i] {
			sw += raw[i]
		} else {
			sl += raw[i]
		}
	}
	start := s.now.AddDate(-2, 0, 0)
	price := 21200.0
	out := make([]Trade, n)
	for i := range out {
		pnl := raw[i] / sl * -grossLoss
		if win[i] {
			pnl = raw[i] / sw * grossWin
		}
		long := rng.IntN(3) > 0
		r := pnl / 300
		move := pnl / 2
		if !long {
			move = -move
		}
		price += rng.NormFloat64() * 120
		out[i] = Trade{
			ID: i + 1, TS: start.Add(time.Duration(i) * 182 * time.Hour).Unix(), Sym: "MNQ", Long: long, Qty: 1,
			Entry: round(price, 2), Exit: round(price+move, 2), R: round(r, 2), PnL: round(pnl, 2),
			Setup: []string{"sweep+fvg", "bos+ob", "vwap reclaim", "liquidity sweep"}[rng.IntN(4)], Source: "backtest",
		}
	}
	return out
}

func (s *Store) Overview() Overview {
	tr := s.backtestTrades()
	eq := make([]float64, 0, len(tr)+1)
	rs := make([]float64, 0, len(tr))
	roll := make([]float64, 0, len(tr))
	bal, peak, dd, sumR, gw, gl := 50000.0, 50000.0, 0.0, 0.0, 0.0, 0.0
	eq = append(eq, bal)
	wins := 0
	for i, t := range tr {
		bal += t.PnL
		eq = append(eq, round(bal, 2))
		rs = append(rs, t.R)
		sumR += t.R
		if t.PnL > 0 {
			wins++
			gw += t.PnL
		} else {
			gl -= t.PnL
		}
		peak = math.Max(peak, bal)
		dd = math.Max(dd, (peak-bal)/300)
		lo := max(0, i-19)
		w := 0
		for _, x := range tr[lo : i+1] {
			if x.PnL > 0 {
				w++
			}
		}
		roll = append(roll, round(float64(w)/float64(i+1-lo), 3))
	}
	gate := []Check{
		{"MNQ_ALLOW_LIVE", false}, {"Broker connection", false}, {"Account discovered", false},
		{"Typed confirmation", false}, {"No open positions", true}, {"Strategy approved for live", false},
		{"Tradovate endpoints verified 4/11", false}, {"Kill switch off", !s.Kill()},
	}
	t := s.now
	return Overview{
		Strategy: "v2",
		Backtest: Stat{N: len(tr), WinRate: round(float64(wins)/float64(len(tr)), 3), PF: round(gw/gl, 2), Net: round(bal-50000, 2), AvgR: round(sumR/float64(len(tr)), 2)},
		Equity:   eq, TradeR: rs, Rolling: roll, MaxDDR: round(dd, 1),
		Forward: Forward{Since: "2026-12-01", Closed: 0, Target: 30, ExpectR: 0.17, PerMo: 3, Balance: 50000},
		Live:    Live{State: "blocked", Gate: gate},
		Events: []Event{
			{t.Add(-4 * time.Minute).Unix(), "feed", "MNQ 1h bar 24,851.25"},
			{t.Add(-19 * time.Minute).Unix(), "scan", "ES 3/6 confluence, htf trend down"},
			{t.Add(-47 * time.Minute).Unix(), "risk", "Setup blocked: outside entry window"},
			{t.Add(-2 * time.Hour).Unix(), "paper", "v2 armed, 03:00 ET window"},
			{t.Add(-5 * time.Hour).Unix(), "learn", "Challenger rejected: n 22 < 30"},
		},
	}
}

func (s *Store) Trades() []Trade {
	tr := s.backtestTrades()
	out := make([]Trade, 0, 30)
	for i := len(tr) - 1; i >= 0 && len(out) < 30; i-- {
		out = append(out, tr[i])
	}
	return out
}

func (s *Store) Backtests() Backtests {
	return Backtests{
		Tried: 480, Qualified: 27, P: 0.07,
		Runs: []Run{
			{"#9", "v2 test period", "1h", 32, 0.66, 2010, 1.68, "5/8"},
			{"#8", "v2", "1h", 96, 0.60, 3766, 1.47, "10/21"},
			{"#7", "v1", "1h", 27, 0.59, 533, 1.34, "7/13"},
			{"#4", "v1 wide stops", "5m", 12, 0.167, -1075, 0.51, "-"},
			{"R1", "v1 sized 1-3", "5m", 12, 0.25, -1634, 0.44, "-"},
		},
		Finalists: []Finalist{
			{1, 120, 0.57, 2207, 52, 0.42, -2221, 0.71, "failed", false},
			{2, 62, 0.60, 2499, 33, 0.64, 1648, 1.50, "passed", true},
			{3, 63, 0.59, 2289, 33, 0.64, 1632, 1.50, "passed", false},
			{4, 60, 0.58, 2128, 29, 0.59, 316, 1.10, "marginal", false},
			{5, 57, 0.60, 1243, 24, 0.42, -935, 0.72, "failed", false},
		},
		Markets: []MarketR{
			{"MNQ", 96, 0.60, 1.47, 0.13}, {"NQ", 95, 0.58, 1.26, 0.08}, {"ES", 111, 0.56, 1.13, 0.02},
			{"YM", 118, 0.42, 0.77, -0.06}, {"RTY", 82, 0.48, 0.83, -0.07},
		},
		MonteCarlo: MonteCarlo{20000, 55, 0.13, 6.9, -3.4, 16.9, 4.2, 8.8},
	}
}

func (s *Store) walk(i int, n int) []float64 {
	rng := rand.New(rand.NewPCG(s.seed, 7))
	common := make([]float64, n)
	for k := range common {
		common[k] = rng.NormFloat64()
	}
	m := symbols[i]
	own := rand.New(rand.NewPCG(s.seed, uint64(100+i)))
	out := make([]float64, n)
	p := m.price
	for k := n - 1; k >= 0; k-- {
		out[k] = p
		z := m.beta*common[k] + math.Sqrt(1-m.beta*m.beta)*own.NormFloat64()
		p /= 1 + z*m.vol
	}
	return out
}

func corr(a, b []float64) float64 {
	n := len(a)
	ra, rb := make([]float64, n-1), make([]float64, n-1)
	for i := 1; i < n; i++ {
		ra[i-1] = a[i]/a[i-1] - 1
		rb[i-1] = b[i]/b[i-1] - 1
	}
	var ma, mb float64
	for i := range ra {
		ma += ra[i]
		mb += rb[i]
	}
	ma /= float64(len(ra))
	mb /= float64(len(rb))
	var c, va, vb float64
	for i := range ra {
		c += (ra[i] - ma) * (rb[i] - mb)
		va += (ra[i] - ma) * (ra[i] - ma)
		vb += (rb[i] - mb) * (rb[i] - mb)
	}
	return c / math.Sqrt(va*vb)
}

func (s *Store) Scanner() []Market {
	const n = 120
	base := s.walk(0, n)
	out := make([]Market, len(symbols))
	for i, m := range symbols {
		c := s.walk(i, n)
		ret := c[n-1]/c[n-25] - 1
		bret := base[n-1]/base[n-25] - 1
		score := 2 + (i*7+int(s.seed))%4
		side := "long"
		if ret < 0 {
			side = "short"
		}
		closes := make([]float64, n)
		for k := range c {
			closes[k] = round(c[k], 2)
		}
		out[i] = Market{Sym: m.sym, Corr: round(corr(base, c), 2), Div: round((ret-bret)*100, 2), Setup: score >= 3 && i != 3, Side: side, Score: score, Close: closes}
	}
	return out
}

func (s *Store) Candles(sym string) (Candles, bool) {
	idx := -1
	for i, m := range symbols {
		if m.sym == sym {
			idx = i
		}
	}
	if idx < 0 {
		return Candles{}, false
	}
	const n = 120
	c := s.walk(idx, n)
	rng := rand.New(rand.NewPCG(s.seed, uint64(200+idx)))
	ohlc := make([]float64, 0, n*4)
	ema := make([]float64, n)
	k := 2.0 / 21
	setups := []int{}
	for i := range c {
		open := c[i]
		if i > 0 {
			open = c[i-1]
		}
		cl := c[i]
		span := math.Abs(cl-open) + cl*symbols[idx].vol*rng.Float64()*0.8
		hi := math.Max(open, cl) + span*rng.Float64()*0.6
		lo := math.Min(open, cl) - span*rng.Float64()*0.6
		ohlc = append(ohlc, round(open, 2), round(hi, 2), round(lo, 2), round(cl, 2))
		if i == 0 {
			ema[i] = cl
		} else {
			ema[i] = round(ema[i-1]+k*(cl-ema[i-1]), 2)
		}
		if i > 20 && rng.IntN(17) == 0 {
			setups = append(setups, i)
		}
	}
	return Candles{Sym: sym, Frame: "1h", OHLC: ohlc, EMA: ema, Setups: setups}, true
}

func (s *Store) Learning() []Model {
	g := func(n, pf, test, cost bool) []Check {
		return []Check{{"n >= 30", n}, {"PF >= 1.2", pf}, {"Untouched test", test}, {"2x costs", cost}}
	}
	return []Model{
		{"original", "v1", "5m", Stat{12, 0.167, 0.51, -1075, -0.38}, g(false, false, false, false), "retired"},
		{"champion", "v2", "1h", Stat{96, 0.60, 1.47, 3766, 0.13}, g(true, true, true, true), "paper forward"},
		{"challenger", "v2.1", "1h", Stat{22, 0.59, 1.31, 612, 0.11}, g(false, true, false, true), "rejected"},
	}
}

func (s *Store) Risk() Risk {
	return Risk{
		Kill:    s.Kill(),
		Allowed: []string{"MNQ"},
		Hard: []Limit{
			{"contracts", "Max contracts", 3, ""}, {"positions", "Open positions", 1, ""},
			{"trades", "Trades per day", 3, ""}, {"stop", "Stop loss", 1, "required"},
			{"average", "Averaging down", 0, "off"}, {"nq", "Full-size NQ", 0, "off"},
		},
		Limits: []Limit{
			{"perTrade", "Risk per trade", 300, "$"}, {"daily", "Daily loss", 600, "$"},
			{"drawdown", "Max drawdown", 2000, "$"}, {"streak", "Consecutive losses", 3, ""},
			{"profitStop", "Daily profit stop", 900, "$"}, {"blackout", "News blackout", 15, "min"},
		},
	}
}
