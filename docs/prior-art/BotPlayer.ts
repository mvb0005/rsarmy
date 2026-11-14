import Player from '#/engine/entity/Player.js';
import { toBase37 } from '#/util/JString.js';
import World from '#/engine/World.js';
import Npc from '#/engine/entity/Npc.js';
import { Interaction } from '#/engine/entity/Interaction.js';
import ServerTriggerType from '#/engine/script/ServerTriggerType.js';
import NpcType from '#/cache/config/NpcType.js';

export class BotPlayer extends Player {
    constructor(username: string) {
        super(username, toBase37(username), 0n);
    }

    processBot() {
        // Simple AI: Find nearest rat and attack it
        if (this.target || this.inCombat) {
            // Already fighting or interacting
            return;
        }

        // Find nearest rat
        let nearestRat: Npc | null = null;
        let minDist = 999;
        const ratId = NpcType.getId('rat');

        if (ratId === -1) {
            return;
        }

        for (const npc of World.npcs) {
            if (npc.isActive && npc.type === ratId && !npc.inCombat) {
                const dist = Math.abs(this.x - npc.x) + Math.abs(this.z - npc.z);
                if (dist < minDist && dist < 15) {
                    minDist = dist;
                    nearestRat = npc;
                }
            }
        }

        if (nearestRat) {
            this.setInteraction(Interaction.ENGINE, nearestRat, ServerTriggerType.APNPC1, { type: nearestRat.type });
            this.opcalled = true;
        }
    }
}
