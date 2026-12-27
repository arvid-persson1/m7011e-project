import express from 'express';
import type { NextFunction, Request, Response } from 'express';
import { createProxyMiddleware } from 'http-proxy-middleware';
import type { Filter, Options, RequestHandler } from 'http-proxy-middleware';

const app = express();

const userService = createProxyMiddleware<Request, Response>({
  target: 'http://localhost:8001',
  pathFilter: ['/api/user', '/api/group','/api/groups','/api/invite','/docs/user-service'],
});


const activityService = createProxyMiddleware<Request, Response>({
  target: 'http://localhost:8000',
  pathFilter: ['/api/task', '/api/tasks', '/api/latest', '/api/timeline', '/api/start', '/api/stop', '/api/active', '/api/current', '/api/activity-service']
});

app.use('/', userService);
app.use('/', activityService);

app.listen(7999);