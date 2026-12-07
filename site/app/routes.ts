import { type RouteConfig, index, route } from "@react-router/dev/routes";

export default [
  index("routes/harness.tsx"),
  route("optimization", "routes/optimization.tsx"),
  route("round-2", "routes/round-two.tsx"),
  route("round-3", "routes/round-three.tsx"),
] satisfies RouteConfig;
