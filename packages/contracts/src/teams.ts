import { z } from 'zod';

// Mirrors GET/PUT /api/teams and `.fluid/teams.json` (crates/fluid-core/src/teams.rs).
export const teamMemberSchema = z.object({
  id: z.string(),
  role: z.string(),
  providerId: z.string(),
  model: z.string().optional(),
  instructions: z.string().optional(),
});
export type TeamMember = z.infer<typeof teamMemberSchema>;

export const teamSchema = z.object({
  id: z.string(),
  name: z.string(),
  members: z.array(teamMemberSchema),
});
export type Team = z.infer<typeof teamSchema>;

export const teamsDocumentSchema = z.object({ teams: z.array(teamSchema) });
export type TeamsDocument = z.infer<typeof teamsDocumentSchema>;

// Mirrors `TeamRun` (crates/fluid-core/src/team_run.rs): the team a Start work run used (ADR-0050).
export const teamRunSchema = z.object({
  teamId: z.string(),
  teamName: z.string(),
  members: z.array(teamMemberSchema),
});
export type TeamRun = z.infer<typeof teamRunSchema>;

// Mirrors `TeamUsage`: which members the traced run spans show ran.
export const memberUsageSchema = z.object({
  id: z.string(),
  role: z.string(),
  providerId: z.string(),
  ran: z.boolean(),
  failed: z.boolean(),
});
export type MemberUsage = z.infer<typeof memberUsageSchema>;

export const teamUsageSchema = z.object({
  teamId: z.string(),
  teamName: z.string(),
  traced: z.boolean(),
  members: z.array(memberUsageSchema),
});
export type TeamUsage = z.infer<typeof teamUsageSchema>;

// Mirrors POST /api/teams/assistant (crates/fluid-server/src/routes/teams_assistant.rs).
// The route only proposes; acceptance is PUT /api/teams.
export const assistantMessageSchema = z.object({
  role: z.enum(['user', 'assistant']),
  content: z.string(),
});
export type AssistantMessage = z.infer<typeof assistantMessageSchema>;

export const teamsAssistantRequestSchema = z.object({
  messages: z.array(assistantMessageSchema),
  teams: teamsDocumentSchema,
});
export type TeamsAssistantRequest = z.infer<typeof teamsAssistantRequestSchema>;

export const teamsAssistantReplySchema = z.object({
  reply: z.string(),
  proposal: teamsDocumentSchema.nullable(),
});
export type TeamsAssistantReply = z.infer<typeof teamsAssistantReplySchema>;
