package platform

import (
	"encoding/json"
	"net/http"
	"regexp"
	"sync"

	"moonrise/server/internal/auth"
)

const (
	maxPages       = 8
	maxWidgets     = 24
	maxCfgKeys     = 6
	maxLayoutBytes = 16 << 10
)

var (
	widgetTypes = map[string]bool{"watch": true, "price": true, "calls": true, "signals": true, "pnl": true, "ticket": true, "heat": true, "moon": true}
	widgetSizes = map[string]bool{"s": true, "m": true, "l": true, "w": true, "t": true}
	idPattern   = regexp.MustCompile(`^[a-z0-9-]{1,32}$`)
	cfgPattern  = regexp.MustCompile(`^[A-Za-z0-9 ._-]{0,24}$`)
)

type LayoutWidget struct {
	ID   string            `json:"id"`
	Type string            `json:"type"`
	Size string            `json:"size"`
	Cfg  map[string]string `json:"cfg,omitempty"`
}

type LayoutPage struct {
	Widgets []LayoutWidget `json:"widgets"`
}

type Layouts struct {
	Pages  []LayoutPage `json:"pages"`
	Active int          `json:"active"`
	Rev    int          `json:"rev"`
}

func (l Layouts) Valid() bool {
	if len(l.Pages) < 1 || len(l.Pages) > maxPages || l.Active < 0 || l.Active >= len(l.Pages) {
		return false
	}
	seen := map[string]bool{}
	for _, p := range l.Pages {
		if len(p.Widgets) > maxWidgets {
			return false
		}
		for _, w := range p.Widgets {
			if !idPattern.MatchString(w.ID) || seen[w.ID] || !widgetTypes[w.Type] || !widgetSizes[w.Size] || len(w.Cfg) > maxCfgKeys {
				return false
			}
			seen[w.ID] = true
			for k, v := range w.Cfg {
				if !cfgPattern.MatchString(k) || k == "" || !cfgPattern.MatchString(v) {
					return false
				}
			}
		}
	}
	return true
}

type LayoutStore struct {
	mu   sync.Mutex
	byID map[string]Layouts
}

func NewLayoutStore() *LayoutStore {
	return &LayoutStore{byID: map[string]Layouts{}}
}

func (s *LayoutStore) Get(user string) (Layouts, bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	l, ok := s.byID[user]
	return l, ok
}

func (s *LayoutStore) Put(user string, l Layouts) Layouts {
	s.mu.Lock()
	defer s.mu.Unlock()
	l.Rev = s.byID[user].Rev + 1
	s.byID[user] = l
	return l
}

func (s *LayoutStore) Register(mux *http.ServeMux) {
	mux.HandleFunc("GET /api/v1/layouts", func(w http.ResponseWriter, r *http.Request) {
		u, ok := auth.FromContext(r.Context())
		if !ok {
			w.WriteHeader(http.StatusUnauthorized)
			return
		}
		l, ok := s.Get(u.Name)
		if !ok {
			w.WriteHeader(http.StatusNoContent)
			return
		}
		writeJSON(w, l)
	})
	mux.HandleFunc("PUT /api/v1/layouts", func(w http.ResponseWriter, r *http.Request) {
		u, ok := auth.FromContext(r.Context())
		if !ok {
			w.WriteHeader(http.StatusUnauthorized)
			return
		}
		var l Layouts
		dec := json.NewDecoder(http.MaxBytesReader(w, r.Body, maxLayoutBytes))
		dec.DisallowUnknownFields()
		if err := dec.Decode(&l); err != nil || !l.Valid() {
			w.WriteHeader(http.StatusBadRequest)
			return
		}
		writeJSON(w, s.Put(u.Name, l))
	})
}
