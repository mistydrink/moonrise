package stream

import (
	"context"
	"fmt"
	"net/http"
	"sync"
	"time"

	"github.com/coder/websocket"

	"moonrise/server/internal/auth"
)

const (
	PerIP        = 4
	sendBuffer   = 64
	writeTimeout = 5 * time.Second
)

type sub struct {
	ch     chan string
	authed bool
}

type Hub struct {
	mu      sync.Mutex
	subs    map[*sub]struct{}
	perIP   map[string]int
	origins []string
}

func NewHub(origins []string) *Hub {
	return &Hub{subs: map[*sub]struct{}{}, perIP: map[string]int{}, origins: origins}
}

func (h *Hub) Count() int {
	h.mu.Lock()
	defer h.mu.Unlock()
	return len(h.subs)
}

func (h *Hub) Publish(msg string, private bool) {
	h.mu.Lock()
	defer h.mu.Unlock()
	for s := range h.subs {
		if private && !s.authed {
			continue
		}
		select {
		case s.ch <- msg:
		default:
		}
	}
}

func (h *Hub) join(ip string, authed bool) (*sub, bool) {
	h.mu.Lock()
	defer h.mu.Unlock()
	if h.perIP[ip] >= PerIP {
		return nil, false
	}
	h.perIP[ip]++
	s := &sub{ch: make(chan string, sendBuffer), authed: authed}
	h.subs[s] = struct{}{}
	return s, true
}

func (h *Hub) leave(ip string, s *sub) {
	h.mu.Lock()
	defer h.mu.Unlock()
	delete(h.subs, s)
	if h.perIP[ip]--; h.perIP[ip] <= 0 {
		delete(h.perIP, ip)
	}
}

func (h *Hub) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	_, authed := auth.FromContext(r.Context())
	ip := auth.ClientIP(r)
	s, ok := h.join(ip, authed)
	if !ok {
		w.WriteHeader(http.StatusTooManyRequests)
		return
	}
	defer h.leave(ip, s)
	c, err := websocket.Accept(w, r, &websocket.AcceptOptions{OriginPatterns: h.origins})
	if err != nil {
		return
	}
	defer c.CloseNow()
	c.SetReadLimit(512)
	ctx := c.CloseRead(r.Context())
	if write(ctx, c, fmt.Sprintf("h %d\n", time.Now().Unix())) != nil {
		return
	}
	ping := time.NewTicker(25 * time.Second)
	defer ping.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case msg := <-s.ch:
			if write(ctx, c, msg) != nil {
				return
			}
		case <-ping.C:
			pctx, cancel := context.WithTimeout(ctx, writeTimeout)
			err := c.Ping(pctx)
			cancel()
			if err != nil {
				return
			}
		}
	}
}

func write(ctx context.Context, c *websocket.Conn, msg string) error {
	ctx, cancel := context.WithTimeout(ctx, writeTimeout)
	defer cancel()
	return c.Write(ctx, websocket.MessageText, []byte(msg))
}
