CREATE TABLE `shops` (
	`guildId` text NOT NULL,
	`userId` text NOT NULL,
	`stockedAt` integer NOT NULL,
	`offers` text NOT NULL,
	CONSTRAINT `shops_pk` PRIMARY KEY(`guildId`, `userId`),
	CONSTRAINT `fk_shops_guildId_userId_players_guildId_userId_fk` FOREIGN KEY (`guildId`,`userId`) REFERENCES `players`(`guildId`,`userId`) ON DELETE CASCADE
);
--> statement-breakpoint
ALTER TABLE `items` ADD `level` integer DEFAULT 1 NOT NULL;