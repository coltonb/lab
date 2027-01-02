CREATE TABLE `learned_spells` (
	`id` integer PRIMARY KEY AUTOINCREMENT,
	`guildId` text NOT NULL,
	`userId` text NOT NULL,
	`rarity` text NOT NULL,
	`name` text NOT NULL,
	`description` text NOT NULL,
	`spell` text NOT NULL,
	CONSTRAINT `fk_learned_spells_guildId_userId_players_guildId_userId_fk` FOREIGN KEY (`guildId`,`userId`) REFERENCES `players`(`guildId`,`userId`) ON DELETE CASCADE
);
--> statement-breakpoint
ALTER TABLE `items` ADD `spell` text;--> statement-breakpoint
ALTER TABLE `players` ADD `manaSpent` integer DEFAULT 0 NOT NULL;