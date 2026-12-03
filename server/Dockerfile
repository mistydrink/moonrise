FROM golang:1.27-alpine AS build
WORKDIR /src
COPY go.mod go.sum ./
RUN go mod download
COPY . .
RUN CGO_ENABLED=0 go build -trimpath -ldflags="-s -w" -o /moonrise ./cmd/moonrise

FROM gcr.io/distroless/static-debian12:nonroot
COPY --from=build /moonrise /moonrise
USER nonroot
EXPOSE 8080
ENTRYPOINT ["/moonrise", "-addr", "0.0.0.0:8080", "-web", "", "-secure"]
