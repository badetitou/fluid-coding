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
  // Member id of the lead; absent means the first member leads.
  lead: z.string().optional(),
});
export type Team = z.infer<typeof teamSchema>;

export const teamsDocumentSchema = z.object({ teams: z.array(teamSchema) });
export type TeamsDocument = z.infer<typeof teamsDocumentSchema>;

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
