import { type RouteConfig, index, route } from "@react-router/dev/routes";

export default [
  index("routes/harness.tsx"),
  route("optimization", "routes/optimization.tsx"),
] satisfies RouteConfig;
