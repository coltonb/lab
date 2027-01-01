CREATE TABLE `consumables` (
	`guildId` text NOT NULL,
	`userId` text NOT NULL,
	`kind` text NOT NULL,
	`count` integer NOT NULL,
	CONSTRAINT `consumables_pk` PRIMARY KEY(`guildId`, `userId`, `kind`),
	CONSTRAINT `fk_consumables_guildId_userId_players_guildId_userId_fk` FOREIGN KEY (`guildId`,`userId`) REFERENCES `players`(`guildId`,`userId`) ON DELETE CASCADE
);
--> statement-breakpoint
ALTER TABLE `runs` ADD `battle` text;