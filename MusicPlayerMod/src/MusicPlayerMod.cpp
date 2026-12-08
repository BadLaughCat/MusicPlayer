#include "MusicPlayerMod.h"
#include <iostream>
#include <memory>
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
	if (WSAStartup(MAKEWORD(2, 2), &wsadata) != 0)
		m_BML->SendIngameMessage("WSAStartup error: " + GetLastError());
	theAddr.sin_family = AF_INET;
	theAddr.sin_port = htons(4736);
	theAddr.sin_addr.S_un.S_addr = inet_addr("127.0.0.1");
	TryConnect();
	m_BML->RegisterCommand(new TheCommand(this));
}

void MusicPlayerMod::OnUnload() {
	Disconnect();
	WSACleanup();
}

void MusicPlayerMod::OnProcess() {
	if (!m_BML->IsPlaying())
		return;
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
	if (theSocket.has_value())
		sendto(*theSocket, iShowSpeed.bytes, sizeof(iShowSpeed), 0, (sockaddr*)&theAddr, sizeof(theAddr));
}

void MusicPlayerMod::TryConnect() {
	Disconnect();
	auto client = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP);
	if (client == INVALID_SOCKET) { m_BML->SendIngameMessage("连接出错"); return; }
	theSocket = client;
	m_BML->SendIngameMessage("连接成功");
}

void MusicPlayerMod::Disconnect() {
	if (theSocket.has_value()) {
		sendto(*theSocket, DoubleBytes(1.).bytes, sizeof(double), 0, (sockaddr*)&theAddr, sizeof(theAddr));
		closesocket(*theSocket);
		theSocket.reset();
		m_BML->SendIngameMessage("断开连接");
	}
}

BML_MOD_ENTRY(IMod*) BMLEntry(IBML* bml) { return new MusicPlayerMod(bml); }
BML_MOD_ENTRY(void) BMLExit(IMod* mod) { delete mod; }