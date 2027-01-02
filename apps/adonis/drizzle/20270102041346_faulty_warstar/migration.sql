CREATE TABLE `duels` (
	`guildId` text NOT NULL,
	`challenger` text NOT NULL,
	`opponent` text NOT NULL,
	`turn` text NOT NULL,
	`step` integer NOT NULL,
	`effects` text NOT NULL,
	`story` text NOT NULL,
	`link` text,
	`updatedAt` integer NOT NULL,
	CONSTRAINT `duels_pk` PRIMARY KEY(`guildId`, `challenger`),
	CONSTRAINT `fk_duels_guildId_challenger_players_guildId_userId_fk` FOREIGN KEY (`guildId`,`challenger`) REFERENCES `players`(`guildId`,`userId`) ON DELETE CASCADE,
	CONSTRAINT `fk_duels_guildId_opponent_players_guildId_userId_fk` FOREIGN KEY (`guildId`,`opponent`) REFERENCES `players`(`guildId`,`userId`) ON DELETE CASCADE
);
--> statement-breakpoint
ALTER TABLE `runs` ADD `link` text;