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
