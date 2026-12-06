import { type RouteConfig, index, route } from "@react-router/dev/routes";

export default [
  index("routes/harness.tsx"),
  route("optimization", "routes/optimization.tsx"),
  route("round-2", "routes/round-two.tsx"),
] satisfies RouteConfig;
