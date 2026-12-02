package invites

import (
	"encoding/json"
	"io"
	"net/http"
	"net/mail"
	"strings"
	"sync"
	"time"

	"moonrise/server/internal/auth"
)

const maxQueue = 50000

type Store struct {
	mu    sync.Mutex
	now   func() time.Time
	queue map[string]time.Time
	limit *auth.Limiter
}

func New(now func() time.Time) *Store {
	if now == nil {
		now = time.Now
	}
	return &Store{now: now, queue: map[string]time.Time{}, limit: auth.NewLimiter(3, time.Minute, now)}
}

func Normalize(raw string) (string, bool) {
	s := strings.TrimSpace(raw)
	if len(s) < 3 || len(s) > 254 || strings.ContainsAny(s, " <>\"") {
		return "", false
	}
	a, err := mail.ParseAddress(s)
	if err != nil || a.Address != s {
		return "", false
	}
	at := strings.LastIndexByte(s, '@')
	if at < 1 || !strings.Contains(s[at+1:], ".") {
		return "", false
	}
	return strings.ToLower(s), true
}

func (s *Store) Len() int {
	s.mu.Lock()
	defer s.mu.Unlock()
	return len(s.queue)
}

func (s *Store) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	if !s.limit.Allow(auth.ClientIP(r)) {
		w.Header().Set("Retry-After", "60")
		w.WriteHeader(http.StatusTooManyRequests)
		return
	}
	b, err := io.ReadAll(http.MaxBytesReader(w, r.Body, 512))
	if err != nil {
		w.WriteHeader(http.StatusBadRequest)
		return
	}
	var req struct {
		Email string `json:"email"`
	}
	if json.Unmarshal(b, &req) != nil {
		w.WriteHeader(http.StatusBadRequest)
		return
	}
	email, ok := Normalize(req.Email)
	if !ok {
		w.WriteHeader(http.StatusUnprocessableEntity)
		return
	}
	s.mu.Lock()
	if _, seen := s.queue[email]; !seen && len(s.queue) < maxQueue {
		s.queue[email] = s.now()
	}
	s.mu.Unlock()
	w.WriteHeader(http.StatusAccepted)
}
