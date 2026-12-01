package gateway

import "context"

type Signal struct {
	Sym        string
	Long       bool
	Confidence float64
}

type Model interface {
	Signals(ctx context.Context, syms []string) ([]Signal, error)
}

type Stub struct{}

func (Stub) Signals(ctx context.Context, _ []string) ([]Signal, error) {
	return nil, ctx.Err()
}
