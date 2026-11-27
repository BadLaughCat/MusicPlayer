#include "MusicPlayerMod.h"
#include <iostream>
#include <memory>
#include <stdlib.h>
#include <string>
#include <vector>
#include <BML/BML.h>
#include <BML/IMod.h>
#include <BML/IBML.h>
#include <BML/ICommand.h>
#include <BML/ILogger.h>
#include <WS2tcpip.h>
#pragma comment(lib, "ws2_32.lib")

void MusicPlayerMod::OnLoad() {
	WSADATA wsadata;
	WSAStartup(MAKEWORD(2, 2), &wsadata);
	m_BML->RegisterCommand(new TheCommand(this));
}

void MusicPlayerMod::OnUnload() {
	Disconnect();
	WSACleanup();
}

void MusicPlayerMod::OnProcess() {
	if (!m_BML->IsPlaying()) {
		lastPos = VxVector();
		iShowSpeed.d = 1.;
	} else {
		auto* array = m_BML->GetArrayByName("CurrentLevel");
		if (array) {
			auto* ball = static_cast<CK3dObject*>(array->GetElementObject(0, 1));
			if (ball) {
				VxVector pos;
				ball->GetPosition(&pos);
				iShowSpeed.d = (pos - lastPos).Magnitude() / m_BML->GetTimeManager()->GetLastDeltaTime() * 1000.;
				lastPos = pos;
			}
		}
	}
	cd++;
	if (cd >= 100 && theSocket.has_value()) {
		char buffer[10];
		itoa(send(*theSocket, iShowSpeed.bytes, sizeof(iShowSpeed), MSG_OOB), buffer, 10);
		m_BML->SendIngameMessage(buffer);
		memset(iShowSpeed.bytes, 0, sizeof(iShowSpeed.bytes));
		cd = 0;
	}
}

void MusicPlayerMod::TryConnect() {
	Disconnect();
	auto client = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
	if (client < 0) { m_BML->SendIngameMessage("连接出错"); return; }
	sockaddr_in addr{};
	addr.sin_family = AF_INET;
	addr.sin_addr.S_un.S_addr = inet_addr("127.0.0.1");
	addr.sin_port = htons(4736);
	if (connect(client, (sockaddr*)&addr, sizeof(addr)) < 0) { m_BML->SendIngameMessage("连接出错"); return; }
	theSocket = client;
	m_BML->SendIngameMessage("连接成功");
}

void MusicPlayerMod::Disconnect() {
	if (theSocket.has_value()) {
		send(*theSocket, DoubleBytes(1.).bytes, sizeof(double), 0);
		closesocket(*theSocket);
		theSocket.reset();
		m_BML->SendIngameMessage("断开连接");
	}
}

BML_MOD_ENTRY(IMod*) BMLEntry(IBML* bml) { return new MusicPlayerMod(bml); }
BML_MOD_ENTRY(void) BMLExit(IMod* mod) { delete mod; }